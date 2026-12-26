#!/usr/bin/env bash
# One-time AWS setup so GitHub Actions can deploy to ONE EC2 instance through SSM,
# with no stored keys and no open SSH port. Run on your Mac with the AWS CLI logged in
# as an admin:   ./infra/github-oidc/setup.sh <instance-id> <region> [github-env]
# Safe to re-run. It prints the three values to put into the GitHub environment.
set -euo pipefail

INSTANCE_ID="${1:?usage: setup.sh <instance-id> <region> [github-env]}"
REGION="${2:?usage: setup.sh <instance-id> <region> [github-env]}"
GH_ENV="${3:-dev}"
REPO="piyushgarg878/ORDER-FLOW"
# GitHub now puts numeric ids in the OIDC "sub" claim for repos like this one:
#   repo:<owner>@<owner-id>/<repo>@<repo-id>:environment:<env>
# The older name-only form is allowed too, so the role works whichever a repo uses.
OWNER_ID=118986313
REPO_ID=1506030165
DEPLOY_ROLE="order-flow-github-deploy"
EC2_ROLE="order-flow-ec2-ssm"
export AWS_DEFAULT_REGION="$REGION"

ACCOUNT="$(aws sts get-caller-identity --query Account --output text)"
OIDC_ARN="arn:aws:iam::${ACCOUNT}:oidc-provider/token.actions.githubusercontent.com"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

echo "1/3 GitHub OIDC identity provider"
if ! aws iam get-open-id-connect-provider --open-id-connect-provider-arn "$OIDC_ARN" >/dev/null 2>&1; then
  aws iam create-open-id-connect-provider --url https://token.actions.githubusercontent.com \
    --client-id-list sts.amazonaws.com --thumbprint-list 6938fd4d98bab03faadb97b34396831e3780aea1 >/dev/null
fi

echo "2/3 Deploy role (only this repo and environment can assume it)"
cat > "$tmp/trust.json" <<JSON
{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Principal":{"Federated":"${OIDC_ARN}"},
 "Action":"sts:AssumeRoleWithWebIdentity",
 "Condition":{"StringEquals":{"token.actions.githubusercontent.com:aud":"sts.amazonaws.com",
  "token.actions.githubusercontent.com:sub":["repo:${REPO}:environment:${GH_ENV}","repo:piyushgarg878@${OWNER_ID}/ORDER-FLOW@${REPO_ID}:environment:${GH_ENV}"]}}}]}
JSON
cat > "$tmp/policy.json" <<JSON
{"Version":"2012-10-17","Statement":[
 {"Sid":"ReadOnlyLookups","Effect":"Allow","Action":["ec2:DescribeInstances","ssm:DescribeInstanceInformation","ssm:GetCommandInvocation","ssm:ListCommandInvocations"],"Resource":"*"},
 {"Sid":"StartThisInstance","Effect":"Allow","Action":"ec2:StartInstances","Resource":"arn:aws:ec2:${REGION}:${ACCOUNT}:instance/${INSTANCE_ID}"},
 {"Sid":"StopThisInstance","Effect":"Allow","Action":"ec2:StopInstances","Resource":"arn:aws:ec2:${REGION}:${ACCOUNT}:instance/${INSTANCE_ID}"},
 {"Sid":"TempSecretHandoff","Effect":"Allow","Action":["ssm:PutParameter","ssm:DeleteParameter"],"Resource":"arn:aws:ssm:${REGION}:${ACCOUNT}:parameter/order-flow/${GH_ENV}/tmp/*"},
 {"Sid":"RunShellOnThisInstance","Effect":"Allow","Action":"ssm:SendCommand","Resource":["arn:aws:ssm:${REGION}::document/AWS-RunShellScript","arn:aws:ec2:${REGION}:${ACCOUNT}:instance/${INSTANCE_ID}"]}]}
JSON
if aws iam get-role --role-name "$DEPLOY_ROLE" >/dev/null 2>&1; then
  aws iam update-assume-role-policy --role-name "$DEPLOY_ROLE" --policy-document "file://$tmp/trust.json"
else
  aws iam create-role --role-name "$DEPLOY_ROLE" --assume-role-policy-document "file://$tmp/trust.json" --max-session-duration 3600 >/dev/null
fi
aws iam put-role-policy --role-name "$DEPLOY_ROLE" --policy-name deploy --policy-document "file://$tmp/policy.json"

echo "3/3 Let the instance talk to SSM (instance profile)"
ASSOC_PROFILE="$(aws ec2 describe-instances --instance-ids "$INSTANCE_ID" --query 'Reservations[0].Instances[0].IamInstanceProfile.Arn' --output text)"
if [ "$ASSOC_PROFILE" = "None" ]; then
  cat > "$tmp/ec2trust.json" <<JSON
{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Principal":{"Service":"ec2.amazonaws.com"},"Action":"sts:AssumeRole"}]}
JSON
  aws iam get-role --role-name "$EC2_ROLE" >/dev/null 2>&1 || aws iam create-role --role-name "$EC2_ROLE" --assume-role-policy-document "file://$tmp/ec2trust.json" >/dev/null
  aws iam attach-role-policy --role-name "$EC2_ROLE" --policy-arn arn:aws:iam::aws:policy/AmazonSSMManagedInstanceCore
  aws iam get-instance-profile --instance-profile-name "$EC2_ROLE" >/dev/null 2>&1 || {
    aws iam create-instance-profile --instance-profile-name "$EC2_ROLE" >/dev/null
    aws iam add-role-to-instance-profile --instance-profile-name "$EC2_ROLE" --role-name "$EC2_ROLE"
    sleep 10; }
  aws ec2 associate-iam-instance-profile --instance-id "$INSTANCE_ID" --iam-instance-profile "Name=$EC2_ROLE" >/dev/null
else
  PROFILE_NAME="${ASSOC_PROFILE##*/}"
  EXISTING_ROLE="$(aws iam get-instance-profile --instance-profile-name "$PROFILE_NAME" --query 'InstanceProfile.Roles[0].RoleName' --output text)"
  aws iam attach-role-policy --role-name "$EXISTING_ROLE" --policy-arn arn:aws:iam::aws:policy/AmazonSSMManagedInstanceCore
fi

# The instance may read the short-lived handoff parameters (used by the Configure server env workflow).
cat > "$tmp/ec2policy.json" <<JSON
{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Action":"ssm:GetParameter","Resource":"arn:aws:ssm:${REGION}:${ACCOUNT}:parameter/order-flow/${GH_ENV}/tmp/*"}]}
JSON
aws iam put-role-policy --role-name "${EXISTING_ROLE:-$EC2_ROLE}" --policy-name order-flow-secret-handoff --policy-document "file://$tmp/ec2policy.json"

cat <<OUT

Done. Add these as VARIABLES (not secrets) in GitHub > Settings > Environments > ${GH_ENV}:
  AWS_ROLE_ARN     = arn:aws:iam::${ACCOUNT}:role/${DEPLOY_ROLE}
  AWS_REGION       = ${REGION}
  EC2_INSTANCE_ID  = ${INSTANCE_ID}
The SSM agent can take a few minutes to register. Check:
  aws ssm describe-instance-information --query 'InstanceInformationList[].[InstanceId,PingStatus]' --output text
OUT

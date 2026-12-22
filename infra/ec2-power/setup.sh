#!/usr/bin/env bash
# One-time setup. Run on your own machine where the AWS CLI is logged in.
# Usage: ./setup.sh <instance-id> <region>
set -euo pipefail
INSTANCE_ID=${1:?instance id, e.g. i-0abc123}
REGION=${2:?region, e.g. ap-south-1}
NAME=order-flow-ec2-power
export AWS_DEFAULT_REGION=$REGION
cd "$(dirname "$0")"

ACCOUNT=$(aws sts get-caller-identity --query Account --output text)
TOKEN=$(openssl rand -hex 24)

# Role the Lambda runs as: logs + start/stop of THIS instance only.
aws iam create-role --role-name $NAME --assume-role-policy-document '{
  "Version":"2012-10-17","Statement":[{"Effect":"Allow",
  "Principal":{"Service":"lambda.amazonaws.com"},"Action":"sts:AssumeRole"}]}' >/dev/null
aws iam attach-role-policy --role-name $NAME \
  --policy-arn arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole
aws iam put-role-policy --role-name $NAME --policy-name ec2-power --policy-document "{
  \"Version\":\"2012-10-17\",\"Statement\":[
  {\"Effect\":\"Allow\",\"Action\":[\"ec2:StartInstances\",\"ec2:StopInstances\"],
   \"Resource\":\"arn:aws:ec2:$REGION:$ACCOUNT:instance/$INSTANCE_ID\"},
  {\"Effect\":\"Allow\",\"Action\":\"ec2:DescribeInstances\",\"Resource\":\"*\"}]}"
sleep 10  # let IAM propagate

rm -f function.zip && zip -q function.zip lambda_function.py
aws lambda create-function --function-name $NAME --runtime python3.12 \
  --handler lambda_function.handler --zip-file fileb://function.zip \
  --role arn:aws:iam::$ACCOUNT:role/$NAME --timeout 15 \
  --environment "Variables={INSTANCE_ID=$INSTANCE_ID,TOKEN=$TOKEN}" >/dev/null
aws lambda wait function-active --function-name $NAME

URL=$(aws lambda create-function-url-config --function-name $NAME \
  --auth-type NONE --query FunctionUrl --output text)
aws lambda add-permission --function-name $NAME --statement-id public-url \
  --action lambda:InvokeFunctionUrl --principal '*' --function-url-auth-type NONE >/dev/null
# Newer accounts also need this second permission for public Function URLs.
aws lambda add-permission --function-name $NAME --statement-id public-invoke \
  --action lambda:InvokeFunction --principal '*' --invoked-via-function-url >/dev/null 2>&1 || true

echo
echo "URL:   $URL"
echo "TOKEN: $TOKEN"
echo "Test:  curl -s -X POST $URL -H 'x-token: $TOKEN' -d '{\"action\":\"status\"}'"

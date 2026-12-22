# ec2-power: Lambda to start/stop the ORDER-FLOW server

One Lambda, one job: start, stop or check a single EC2 instance. Nothing else.

- Reached through a Lambda Function URL, protected by a secret token (`x-token` header).
- IAM role can only start/stop **that one instance** (plus read-only describe, which AWS requires `*` for).

## Setup (once)
On your Mac, with the AWS CLI logged in:

    ./infra/ec2-power/setup.sh <instance-id> <region>

It prints the URL and the token. Keep the token private; do not paste it in chat or commit it.

## Use

    curl -s -X POST "$URL" -H "x-token: $TOKEN" -d '{"action":"start"}'   # or stop / status

Returns `{"action":"start","state":"pending","public_ip":null}`. Start takes about a minute;
poll `status` until `running`. Note: the public IP changes on each start unless you attach an Elastic IP.

## Teardown
Delete the Lambda `order-flow-ec2-power` and the IAM role of the same name.

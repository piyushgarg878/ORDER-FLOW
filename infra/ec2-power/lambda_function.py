"""Start / stop / status for ONE EC2 instance, called over a Lambda Function URL.

Env vars: INSTANCE_ID (required), TOKEN (required shared secret).
Call:  POST <function-url>  header  x-token: <TOKEN>  body {"action": "start|stop|status"}
"""
import hmac
import json
import os

import boto3

ec2 = boto3.client("ec2")
INSTANCE_ID = os.environ["INSTANCE_ID"]
TOKEN = os.environ["TOKEN"]


def _resp(code, body):
    return {
        "statusCode": code,
        "headers": {"content-type": "application/json"},
        "body": json.dumps(body),
    }


def _state():
    r = ec2.describe_instances(InstanceIds=[INSTANCE_ID])
    inst = r["Reservations"][0]["Instances"][0]
    return {
        "state": inst["State"]["Name"],
        "public_ip": inst.get("PublicIpAddress"),
    }


def handler(event, context):
    headers = {k.lower(): v for k, v in (event.get("headers") or {}).items()}
    if not hmac.compare_digest(headers.get("x-token", ""), TOKEN):
        return _resp(401, {"error": "unauthorized"})

    try:
        body = json.loads(event.get("body") or "{}")
    except ValueError:
        return _resp(400, {"error": "invalid json"})

    action = body.get("action")
    if action == "start":
        ec2.start_instances(InstanceIds=[INSTANCE_ID])
    elif action == "stop":
        ec2.stop_instances(InstanceIds=[INSTANCE_ID])
    elif action != "status":
        return _resp(400, {"error": "action must be start, stop or status"})

    return _resp(200, {"action": action, **_state()})

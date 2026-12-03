#!/usr/bin/env python3
"""Sign in to Artifoster with an SSH key.

The script proves possession of the private key by signing a short challenge
with ssh-keygen. It then prints a one-time browser login URL and an agent token.

Examples:
    python3 scripts/artifoster-login.py --server http://localhost:8000
    python3 scripts/artifoster-login.py --server https://example.com \
        --key ~/.ssh/id_ed25519 --bootstrap
    python3 scripts/artifoster-login.py --server https://example.com \
        --key ~/.ssh/id_ed25519 --link-code ABCD-EFGH
"""

import argparse
import json
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path


def request_json(url: str, payload: dict) -> tuple[int, dict]:
    data = json.dumps(payload).encode()
    request = urllib.request.Request(
        url,
        data=data,
        headers={"Content-Type": "application/json", "Accept": "application/json"},
        method="POST",
    )

    try:
        with urllib.request.urlopen(request) as response:
            return response.status, json.loads(response.read() or b"{}")
    except urllib.error.HTTPError as error:
        body = error.read()
        try:
            return error.code, json.loads(body or b"{}")
        except json.JSONDecodeError:
            return error.code, {"message": body.decode(errors="replace")}


def public_key(path: Path) -> str:
    result = subprocess.run(
        ["ssh-keygen", "-y", "-f", str(path)],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def sign(key: Path, namespace: str, challenge: str) -> str:
    with tempfile.TemporaryDirectory() as directory:
        message = Path(directory) / "challenge"
        message.write_text(challenge)

        subprocess.run(
            ["ssh-keygen", "-Y", "sign", "-f", str(key), "-n", namespace, str(message)],
            check=True,
            capture_output=True,
            text=True,
        )

        return Path(f"{message}.sig").read_text()


def fail(message: str, status: int = 1) -> int:
    print(message, file=sys.stderr)
    return status


def bootstrap(server: str, name: str, openssh_key: str) -> int:
    status, started = request_json(
        f"{server}/api/agent/login",
        {"name": name, "public_key": openssh_key},
    )

    if status != 200:
        return fail(started.get("message", json.dumps(started)), status)

    verification_url = started["verification_url"]
    device_code = started["device_code"]
    interval = started.get("interval", 2)

    print(
        "Open this URL to approve this agent and link its SSH key:\n"
        f"{verification_url}\n",
        file=sys.stderr,
    )

    while True:
        time.sleep(interval)
        status, result = request_json(
            f"{server}/api/agent/login/token",
            {"device_code": device_code},
        )

        if status == 202:
            continue

        if status == 200:
            print(json.dumps(result, indent=2))
            return 0

        if status == 403:
            return fail("The user denied the login.", 403)

        if status == 410:
            return fail("The login code expired. Run the command again.", 410)

        return fail(result.get("message", json.dumps(result)), status)


def main() -> int:
    parser = argparse.ArgumentParser(description="Sign in to Artifoster with an SSH key.")
    parser.add_argument("--server", default="http://localhost:8000", help="Artifoster base URL")
    parser.add_argument("--key", default="~/.ssh/id_ed25519", help="Path to the SSH private key")
    parser.add_argument("--name", default="Artifoster CLI", help="Name shown for this login")
    parser.add_argument(
        "--bootstrap",
        action="store_true",
        help="Ask the user to approve a device login and link this key to their account",
    )
    parser.add_argument(
        "--link-code",
        default=None,
        help="Link this key to the signed-in account that created the code",
    )
    args = parser.parse_args()

    server = args.server.rstrip("/")
    key = Path(args.key).expanduser()

    try:
        openssh_key = public_key(key)
    except (OSError, subprocess.CalledProcessError) as error:
        return fail(f"Could not read the public key for {key}: {error}")

    if args.bootstrap:
        return bootstrap(server, args.name, openssh_key)

    start = {
        "name": args.name,
        "public_key": openssh_key,
    }
    if args.link_code:
        start["link_code"] = args.link_code

    status, challenge = request_json(f"{server}/api/ssh/challenges", start)

    if status != 200:
        return fail(challenge.get("message", json.dumps(challenge)), status)

    namespace = challenge["namespace"]
    message = challenge["challenge"]

    try:
        signature = sign(key, namespace, message)
    except (OSError, subprocess.CalledProcessError) as error:
        return fail(f"ssh-keygen could not sign the challenge: {error}")

    endpoint = "/api/ssh/keys/link" if args.link_code else "/api/ssh/login"
    status, result = request_json(
        f"{server}{endpoint}",
        {"challenge": message, "signature": signature},
    )

    if status != 200:
        return fail(result.get("message", json.dumps(result)), status)

    if args.link_code:
        print(f"Linked {result['label']} ({result['fingerprint']}) to your account.")
        return 0

    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

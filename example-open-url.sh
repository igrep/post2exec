#!/bin/bash

set -eu

# Quick-and-dirty example of how to call the open-url command to open a url in the default browser on Windows from Linux.
url="$(echo "$1" | sed 's/"/\\"/g')"

curl \
  -X POST \
  http://127.0.0.1:3000/execute \
  -H "Content-Type: application/json" \
  -d '{ "command": "open-url", "extra_args": ["'"$url"'"] }'

#!/bin/sh

fixtures=$(dirname "$0")
localhost='::1'
port=1337

python3 -m http.server --bind "$localhost" --directory "$fixtures" "$port"

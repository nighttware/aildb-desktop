#!/bin/sh
# The source of the MSI with the payloads it carries: the line
# `<!-- PAYLOAD_FILES -->` of TEMPLATE gives its place to a file for
# each archive `<variant>.tar.gz` of the directory PAYLOADS.
#
#   sh tools/wxs.sh TEMPLATE PAYLOADS > SOURCE
#
# git writes the template with the line endings of Windows there, so
# the carriage return at the end of a line is no part of it. Without
# the line, or without an archive, it fails: the MSI would be made all
# the same, and what it installs would have no variant to install.
set -eu

template=$1
payloads=$2
cr=$(printf '\r')

lines=
for archive in "$payloads"/*.tar.gz; do
	[ -f "$archive" ] || continue
	base=$(basename "$archive" .tar.gz)
	command -v cygpath >/dev/null 2>&1 && archive=$(cygpath -w "$archive")
	lines="$lines            <File Id=\"Payload_$base\" Source=\"$archive\" KeyPath=\"no\" />
"
done
if [ -z "$lines" ]; then
	echo "wxs: no payload in $payloads" >&2
	exit 1
fi

found=
while IFS= read -r line || [ -n "$line" ]; do
	line=${line%"$cr"}
	if [ "$line" = "<!-- PAYLOAD_FILES -->" ]; then
		printf '%s' "$lines"
		found=1
	else
		printf '%s\n' "$line"
	fi
done < "$template"
if [ -z "$found" ]; then
	echo "wxs: $template has no line for the payloads" >&2
	exit 1
fi

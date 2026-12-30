#!/bin/sh
# On Windows, whether a program that was started has opened its window:
# within WAIT seconds, 30 unless it is named, one of its processes has a window of this
# title. The program is then ended.
#
#   sh tools/window-check.sh PROGRAM.exe TITLE
#
# A program that says in a message that its window failed runs too,
# and the message has another title.
set -eu

program=$1
title=$2

for _ in $(seq "${WAIT-30}"); do
	# the title is the last column
	if tasklist //V //FO CSV //NH //FI "IMAGENAME eq $program" | tr -d '\r' |
		grep -qF ",\"$title\""; then
		taskkill //IM "$program" //F
		# its files are free once it has ended
		sleep 1
		echo "window-check: $program opened \"$title\""
		exit 0
	fi
	sleep 1
done
echo "window-check: $program opened no window \"$title\":" >&2
tasklist //V //FO CSV //NH //FI "IMAGENAME eq $program" >&2
taskkill //IM "$program" //F >&2 || true
exit 1

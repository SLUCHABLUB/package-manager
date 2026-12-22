#!/bin/sh

set -euo pipefail

# This script collects all libraries linked to by the elves in an image and puts them in the image.

# Filter out common non-elf files to speed up the filtering.
EXTRA_FILTERS="! ( $({
    is_first=true

    for extension in c cpp css h html jpg js json md png rs S sh svg toml txt woff2 xml yml; do
        if ! $is_first; then
            printf ' -o '
        else
            is_first=false
        fi

        printf -- '-name *.%s' "$extension"
    done
}) )"

image="$1"

image="$(realpath -e "$image")"
test -d "$image"

# Find does the globing.
set -o noglob

# shellcheck disable=SC2086
find "$image" -type f -a $EXTRA_FILTERS | while IFS= read -r file; do
    # exit 1
    header="$(head -c 4 "$file" | tr -d '[:cntrl:'])"

    if [ "$header" != "ELF" ]; then
        continue
    fi

    ldd "$file" 2> /dev/null | while read -r _name arrow location _address; do
        if [ "$arrow" != "=>" ]; then
            continue
        fi

        if [ "$location $_address" = "not found" ]; then
            # This should mean that the file is included in the image.
            continue
        fi

        printf '%s\n' "$location"
    done
done | LANG=C sort | uniq | while IFS= read -r file; do
    case "$file" in
        # This is a bad heuristic, but it probably means that the file can be found in the image.
        /home/*) continue ;;
        *) ;;
    esac

    target_path="$image/lib/$(basename $file)"

    mkdir -p "$(dirname "$target_path")"

    # We follow symbolic links here. We should really process non-relative links though.
    cp -H "$file" "$target_path"
done

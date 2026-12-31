#!/bin/sh
# Writes the licenses of everything in the app to crates/app/LICENSES.txt, which the bundle takes.
# Stops when a library has no text, so no release goes out without one.
# Needs cargo-about: make setup
# Usage: scripts/licenses.sh
set -e
cd "$(dirname "$0")/.."
file=crates/app/LICENSES.txt
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
rm -f "$file"

cargo about generate --locked --fail --manifest-path crates/app/Cargo.toml --config about.toml \
    --output-file "$folder/all" assets/licenses.hbs 2> "$folder/log" || { cat "$folder/log" >&2; exit 1; }
# cargo-about does not know the license of Slint. Its text is in the notices.
if grep -v "LicenseRef-Slint-Royalty-free-2.0 has no license file" "$folder/log" >&2; then
    echo "cargo-about could not read every license." >&2
    exit 1
fi

# A standard text has no name of an author, and most licenses ask for it. So the notices need the libraries that
# have no text, and those with a text that nobody filled in.
awk -v needed="$folder/needed" -v texts="$folder/texts" '
    function flush() {
        if (empty) printf "%s", users > needed
        else printf "%s", block > texts
        block = users = ""; empty = inside = 0
    }
    BEGIN { printf "" > needed }
    /^@@NO-TEXT@@ / { print $2, $3, $4 > needed; next }
    /^=== .* ===$/ { flush(); listing = 1 }
    listing && /^- / { users = users $2 " " $3 " " $4 "\n"; inside = 1 }
    inside && /^$/ { listing = 0 }
    /<year>|<owner>|<copyright holders>/ { empty = 1 }
    { block = block $0 "\n" }
    END { flush() }
' "$folder/all"
missing=
while read -r name version address; do
    address=$(echo "$address" | sed 's,^http:,https:,; s,/$,,; s,\.git$,,')
    if ! grep -qxF "=== $address ===" assets/notices.txt; then
        echo "$name $version has no license text in its package. Add the one from $address to assets/notices.txt." >&2
        missing=yes
    fi
done < "$folder/needed"
[ -z "$missing" ]

{
    echo "Midmari"
    echo
    cat LICENSE
    echo
    echo "The parts below have licenses of their own."
    echo
    echo "=== The recordings of the scenes ==="
    echo
    echo "Cut for Midmari, under the Pixabay Content License:"
    echo "https://pixabay.com/service/license-summary/"
    echo "Do not give out one of them on its own."
    echo
    echo "- \"Birds singing in and leaves rustling with the wind\" by freesound_community"
    echo "- \"River Night (Mono)\" by PeterLin07"
    echo "- \"Sonido Ambiente Desierto\" by EstudioCoati"
    echo "- \"Inside Old Train\" by kokoreli777"
    echo "- \"Howling polar wind\" by TanwerAman"
    echo "- \"Background Nasheed 6\" by I_read_quran"
    echo
    for font in "Ubuntu Sans:UbuntuSans-UFL" "Noto Kufi Arabic:NotoKufiArabic-OFL" "Noto Naskh Arabic:NotoNaskhArabic-OFL" \
        "Noto Sans Devanagari:NotoSansDevanagari-OFL" "Noto Sans SC:NotoSansSC-OFL"; do
        echo "=== The font ${font%:*} ==="
        echo
        cat "crates/app/ui/theme/${font#*:}.txt"
        echo
    done
    # The first lines are for the people who change the file.
    sed -n '/^===/,$p' assets/notices.txt
    cat -s "$folder/texts"
} > "$file"
echo "$file"

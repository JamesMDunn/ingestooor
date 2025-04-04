#!/bin/bash

DIR="${1:-.}"

find "$DIR" -type f -name "*.json" | while read -r file; do
  echo "Converting $file..."
  anchor idl convert "$file" > "${file}.converted" && mv "${file}.converted" "$file"
done

echo "All IDLs converted."

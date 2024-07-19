#!/bin/bash

# The URL to download
url="https://api.mainnet-beta.solana.com/snapshot.tar.bz2"

# Get the final URL after redirects
echo "Resolving final URL..."
final_url=$(curl -L -o /dev/null -w %{url_effective} "$url")

echo "Resolved URL: $final_url"

# Extract the filename from the final URL
filename=$(basename "$final_url")

echo "Saving as $filename"

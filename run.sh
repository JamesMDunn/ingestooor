#!/bin/sh
echo "Running Services (${1})"

echo "Failure on next line is fine, it's a one time success"
docker network create shared-backend

docker-compose -f docker-compose.yml -f docker-compose.dev.yml up $1

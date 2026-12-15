#!/usr/bin/env bash
# Run the HTTP suite against a fresh loopback-only MinIO bucket.
set -euo pipefail
cd "$(dirname "$0")/.."
export AWS_ACCESS_KEY_ID=terratest AWS_SECRET_ACCESS_KEY="$(openssl rand -hex 24)"
export AWS_DEFAULT_REGION=us-east-1 AWS_EC2_METADATA_DISABLED=true
export MINIO_ROOT_USER="$AWS_ACCESS_KEY_ID" MINIO_ROOT_PASSWORD="$AWS_SECRET_ACCESS_KEY"
id=$(docker run --rm -d -e MINIO_ROOT_USER -e MINIO_ROOT_PASSWORD -p 127.0.0.1::9000 \
    "${TERRA_MINIO_IMAGE:-pgsty/minio:RELEASE.2026-08-04T00-00-00Z}" server /data)
trap 'docker stop "$id" >/dev/null' EXIT
export TERRA_TEST_S3="http://$(docker port "$id" 9000/tcp)"
for _ in {1..40}; do
    curl -fs "$TERRA_TEST_S3/minio/health/ready" >/dev/null && break
    sleep .5
done
aws --endpoint-url "$TERRA_TEST_S3" s3 mb s3://terra-smoke
python3 tests/smoke.py

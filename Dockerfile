# Build the native release on Ubuntu 24.04 with cargo build --locked --release.
FROM nginx:stable-alpine@sha256:83cc137be6094da4a311e2882a048eb15d463ff06250f4c05dd611d27468bdce AS certificates
FROM ubuntu:24.04@sha256:534baea6a22c03a63003dbc8dbe78fe34bc0d7e595d9a9dc9834884ff530eb55
COPY --from=certificates /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --chmod=755 target/release/terra-cms /usr/local/bin/terra-cms
COPY --chmod=755 deploy/container.sh /usr/local/bin/container
RUN install -d -o 10001 -g 10001 -m 0700 /var/lib/terra
WORKDIR /var/lib/terra
USER 10001:10001
ENV TERRA_SCHEMA_MODE=check
HEALTHCHECK --interval=30s --timeout=6s --start-period=15s CMD ["terra-cms","probe"]
ENTRYPOINT ["/usr/local/bin/container"]
CMD ["serve"]

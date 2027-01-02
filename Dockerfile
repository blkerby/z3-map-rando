# syntax=docker/dockerfile:1

# Package the output of `npm run build`. This must have the same Ubuntu version as the machine that ran it, or a newer
# one, since the server needs its glibc version.
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -r /var/lib/apt/lists/*
WORKDIR /app
COPY build/z3-map-rando-server /usr/local/bin/
COPY frontend/build/ frontend/build/
COPY build/logic_catalog.bin build/retiling_catalog.bin build/patch_catalog.bin build/preset_catalog.bin build/version.txt build/build-id build/
RUN mkdir maps
COPY --chmod=644 maps/map_pool.bin maps/map_pool.bin

ARG GENERATOR_COMMIT
ENV Z3_GENERATOR_COMMIT=${GENERATOR_COMMIT}
USER 65534:65534
EXPOSE 8080
ENTRYPOINT ["z3-map-rando-server", "--bind", "0.0.0.0:8080"]

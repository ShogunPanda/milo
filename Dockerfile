FROM ghcr.io/nodejs/wasm-builder@sha256:5ecea9516595a114abd0f1b8f5458b293f116fe40906249b61b5f2be040bc203

CMD ["sh", "/src/scripts/wasm/build.sh", "docker"]

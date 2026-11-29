# Build Semaphore's Linux packages inside Docker — no Rust or Tauri system
# libraries needed on the host, only Docker.
#
#   make              build the .deb  (output in ./packages)
#   make appimage     build the .AppImage
#   make all-linux    build both
#   make install      build the .deb and install it with apt (asks for sudo)
#   make test         run the Rust + frontend test suites in the container
#   make shell        open a shell in the build container
#   make clean        remove ./packages and the Docker build output
#
# The first run downloads the toolchain image and crates (several minutes);
# later runs reuse the cached image, crates and target/ directory.

IMAGE      ?= semaphore-linux-build
CACHE_DIR  ?= $(HOME)/.cache/semaphore-build
OUT_DIR    ?= packages
VERSION    := $(shell node -p "require('./package.json').version" 2>/dev/null)

DOCKER_RUN = docker run --rm \
	--user $(shell id -u):$(shell id -g) \
	-v "$(CURDIR)":/src \
	-v "$(CACHE_DIR)/cargo":/cache/cargo \
	-v "$(CACHE_DIR)/npm":/cache/npm \
	$(IMAGE)

.DEFAULT_GOAL := deb
.PHONY: deb appimage all-linux install test shell image clean

image:
	docker build -t $(IMAGE) -f docker/linux-build.Dockerfile docker

$(CACHE_DIR):
	mkdir -p "$(CACHE_DIR)/cargo" "$(CACHE_DIR)/npm"

# Usage: $(call tauri_build,<bundles>)
define tauri_build
	$(DOCKER_RUN) bash -c 'set -e; npm ci; npx tauri build --bundles $(1)'
	mkdir -p $(OUT_DIR)
endef

deb: image | $(CACHE_DIR)
	$(call tauri_build,deb)
	cp target/release/bundle/deb/*.deb $(OUT_DIR)/
	@echo "\n.deb ready:" && ls -1 $(OUT_DIR)/*.deb

appimage: image | $(CACHE_DIR)
	$(call tauri_build,appimage)
	cp target/release/bundle/appimage/*.AppImage $(OUT_DIR)/
	@echo "\nAppImage ready:" && ls -1 $(OUT_DIR)/*.AppImage

all-linux: image | $(CACHE_DIR)
	$(call tauri_build,deb$(,)appimage)
	cp target/release/bundle/deb/*.deb target/release/bundle/appimage/*.AppImage $(OUT_DIR)/
	@echo "\nPackages ready:" && ls -1 $(OUT_DIR)

install: deb
	sudo apt install -y ./$(OUT_DIR)/Semaphore_$(VERSION)_amd64.deb

test: image | $(CACHE_DIR)
	$(DOCKER_RUN) bash -c 'set -e; npm ci; npm test; cargo build -q -p semctl --bin semctl; cargo test -p sem-core -p semctl'

shell: image | $(CACHE_DIR)
	docker run --rm -it --user $(shell id -u):$(shell id -g) \
		-v "$(CURDIR)":/src -v "$(CACHE_DIR)/cargo":/cache/cargo \
		-v "$(CACHE_DIR)/npm":/cache/npm $(IMAGE) bash

clean:
	rm -rf $(OUT_DIR) target/release/bundle

, := ,

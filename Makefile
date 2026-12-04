PREFIX ?= /usr
DESTDIR ?=
BUILD_DIR := build

RUSTC ?= rustc
CXX ?= g++
PKG_CONFIG ?= pkg-config

QT_CFLAGS := $(shell PKG_CONFIG_PATH="$${PKG_CONFIG_PATH}:/opt/qt6/lib/pkgconfig" $(PKG_CONFIG) --cflags Qt6Widgets 2>/dev/null)
QT_LIBS := $(shell PKG_CONFIG_PATH="$${PKG_CONFIG_PATH}:/opt/qt6/lib/pkgconfig" $(PKG_CONFIG) --libs Qt6Widgets 2>/dev/null)
QT_RPATH := $(if $(findstring /opt/qt6/lib,$(QT_LIBS)),-Wl,-rpath,/opt/qt6/lib,)

.PHONY: all build cli gui install uninstall clean

all: build

build: cli gui

cli: $(BUILD_DIR)/orion-install $(BUILD_DIR)/orion-remove

gui: $(BUILD_DIR)/orion-apps-manager

$(BUILD_DIR):
	@mkdir -p $(BUILD_DIR)

$(BUILD_DIR)/orion-install: src/orion_install.rs | $(BUILD_DIR)
	$(RUSTC) -O -C strip=symbols $< -o $@

$(BUILD_DIR)/orion-remove: src/orion_remove.rs | $(BUILD_DIR)
	$(RUSTC) -O -C strip=symbols $< -o $@

$(BUILD_DIR)/orion-apps-manager: src/orion_apps_manager.cpp | $(BUILD_DIR)
	@test -n "$(QT_LIBS)" || (echo "ERRO: Qt6Widgets nao encontrado via pkg-config." >&2; exit 1)
	$(CXX) -O2 -s -std=c++17 -fPIC $< -o $@ $(QT_CFLAGS) $(QT_LIBS) $(QT_RPATH)

install:
	PREFIX="$(PREFIX)" DESTDIR="$(DESTDIR)" ./install.sh

uninstall:
	PREFIX="$(PREFIX)" DESTDIR="$(DESTDIR)" ./uninstall.sh

clean:
	rm -rf $(BUILD_DIR)

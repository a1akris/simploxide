# Builds simplex-chat into a static library. Everything cabal downloads or produces stays in this
# directory, so it can be mounted into a container and reused between builds.
#
#   make, make bundled-ghc   GHC libraries inside libsimplex.a, binaries must be linked with -no-pie
#   make shared-ghc          GHC libraries linked at run time
#   make clean               remove the results
#   make distclean           remove everything, including compiled packages
#
# Results are written to out/<target>/. Point SIMPLEX_STATIC_DIR there.

GHC         ?= ghc
GHC_PKG     ?= ghc-pkg
CABAL       ?= cabal
GHC_VERSION := 9.6.7

export CABAL_DIR := $(CURDIR)/cabal-home
STORE_DIR   := $(CURDIR)/cabal-store
INDEX_STAMP := $(CABAL_DIR)/.index-$(shell sed -n 's/^index-state: *\([0-9-]*\).*/\1/p' cabal.project)

MODES := bundled-ghc shared-ghc

.PHONY: all $(MODES) check clean distclean

all: bundled-ghc

$(MODES): %: check $(INDEX_STAMP)
	$(CABAL) --store-dir="$(STORE_DIR)" build lib:simplex-chat \
	    --project-file=$*.project \
	    --builddir=dist-newstyle/$* \
	    --with-compiler="$(GHC)"
	GHC="$(GHC)" GHC_PKG="$(GHC_PKG)" bash bundle.sh $*

check:
	@test "$$($(GHC) --numeric-version)" = "$(GHC_VERSION)" || { \
	    echo "ERROR: GHC $(GHC_VERSION) is required. Run 'ghcup set ghc $(GHC_VERSION)' or pass GHC=ghc-$(GHC_VERSION)"; \
	    exit 1; }

$(INDEX_STAMP): | check
	$(CABAL) update
	@touch $@

clean:
	rm -rf out dist-newstyle

distclean: clean
	rm -rf cabal-store cabal-home

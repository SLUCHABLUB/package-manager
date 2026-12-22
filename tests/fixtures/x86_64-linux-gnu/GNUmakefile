.PHONY: all clean

all: cargo cc ld cargo.tar cc.tar ld.tar

%.tar: %
	tar cf $@ $<

CARGO_IMAGE != ../../scripts/find-cargo-image.sh

# TODO: Download from static.rustlang.org.
cargo:
	cp -r "${CARGO_IMAGE}" cargo
	../../scripts/collect-libraries.sh cargo

CC != command -v cc

# TODO: Download (pinned & hashed) from somewhere.
cc:
	mkdir -p cc/bin
	cp -H "${CC}" cc/bin/cc
	../../scripts/collect-libraries.sh cc

LD != command -v ld

# TODO: Download (pinned & hashed) from somewhere.
ld:
	mkdir -p ld/bin
	cp -H "${LD}" ld/bin/ld
	../../scripts/collect-libraries.sh ld

clean:
	rm -fr cargo cc ld

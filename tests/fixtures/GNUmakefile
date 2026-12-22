.PHONY: all clean

# TODO: Compress most of the tarballs.
all: cargo cc ld hello.txt.tar hello-rs.tar cargo.tar cc.tar ld.tar

CARGO_IMAGE != ../scripts/find-cargo-image.sh
CC != command -v cc
LD != command -v ld

%.tar: %
	tar cf $@ $<

cargo:
	cp -r "${CARGO_IMAGE}" cargo
	../scripts/collect-libraries.sh cargo

cc:
	mkdir -p cc/bin
	cp -H "${CC}" cc/bin/cc
	../scripts/collect-libraries.sh cc

ld:
	mkdir -p ld/bin
	cp -H "${LD}" ld/bin/ld
	../scripts/collect-libraries.sh ld

clean:
	# TODO: We should probably assert that we're in the right directory...
	rm -fr cargo
	rm -fr cc
	rm -fr ld
	rm -fr *.tar

# TODO: Make this a Tupfile?
.PHONY: all clean

# TODO: Compress most of the tarballs.
all: hello.txt.tar hello-rs.tar
	${MAKE} -C x86_64-linux-gnu all

%.tar: %
	tar cf $@ $<

clean:
	# TODO: We should probably assert that we're in the right directory...
	rm -fr *.tar
	${MAKE} -C x86_64-linux-gnu clean

A completely experimental project exploring whether a hash map
can keep throughput usable in the 95-99% load range, something
SwissTable-based maps do not generally operate in.

SwissTable-based hash maps, like hashbrown, lean heavily on
SIMD group scans to deliver peak performance at low to moderate
load. Their open-addressing probe scheme terminates on empty slots,
which becomes scarce near-full, so they pay large penalties at high
load (and avoid it by growing at 7/8, trading memory instead).

This project keeps the SIMD metadata plane but replaces the probing,
to assess whether usable throughput can be sustained across low,
mid, and high load ranges.

# RAR, 7z and tar with libarchive

(2027-01-01, #115) libarchive has its own code for RAR under the BSD licence. UnRAR, which most programs use, forbids some uses and so doesn't fit free
software. There are young RAR libraries in Rust; where their knowledge of the format comes from isn't clear, so they weren't chosen.

It is C code that reads files from strangers, and errors in it are found every few months. So only the three formats are built in, its memory is
limited, and its version is to be looked at before each release. 84,000 files that were damaged on purpose found no error in it, except one that we avoid by not asking
for passwords before the format is known. Zip files stay with our own reader.

The files are in `vendor/libarchive` and not downloaded, so that the tests on a PC run the same code as the console.

The Switch can't give a second handle of an open file (`File::try_clone`): only the emulator showed it, as all PC tests passed.

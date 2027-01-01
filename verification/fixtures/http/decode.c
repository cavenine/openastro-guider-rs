// Independent readers for HTTP-001. Each consumes one response body on stdin.
#include <stdio.h>
#include <string.h>
#include <fitsio.h>
#include <jpeglib.h>

enum { side = 33 };

static int read_fits(void)
{
    fitsfile *file = NULL;
    int status = 0, dimensions = 0, type = 0;
    long size[2] = {0};
    unsigned short pixels[side * side];
    fits_open_file(&file, "-", READONLY, &status);
    fits_get_img_param(file, 2, &type, &dimensions, size, &status);
    if (!status && (dimensions != 2 || type != SHORT_IMG || size[0] != side || size[1] != side)) {
        fprintf(stderr, "Expected 33x33 BITPIX=16, got %d axes %ldx%ld BITPIX=%d\n",
                dimensions, size[0], size[1], type);
        return 1;
    }
    fits_read_img(file, TUSHORT, 1, side * side, NULL, pixels, NULL, &status);
    if (file)
        fits_close_file(file, &status);
    if (status) {
        fits_report_error(stderr, status);
        return 1;
    }
    return fwrite(pixels, sizeof pixels, 1, stdout) != 1;
}

static int read_jpeg(void)
{
    struct jpeg_decompress_struct image;
    struct jpeg_error_mgr errors;
    image.err = jpeg_std_error(&errors);
    jpeg_create_decompress(&image);
    jpeg_stdio_src(&image, stdin);
    jpeg_read_header(&image, TRUE);
    if (image.image_width != side || image.image_height != side) {
        fprintf(stderr, "Expected 33x33 JPEG, got %ux%u\n", image.image_width, image.image_height);
        return 1;
    }
    image.out_color_space = JCS_GRAYSCALE;
    jpeg_start_decompress(&image);
    while (image.output_scanline < side) {
        JSAMPLE buffer[side];
        JSAMPROW row = buffer;
        if (jpeg_read_scanlines(&image, &row, 1) != 1 || fwrite(buffer, 1, side, stdout) != side)
            return 1;
    }
    jpeg_finish_decompress(&image);
    jpeg_destroy_decompress(&image);
    return errors.num_warnings != 0;
}

int main(int argc, char **argv)
{
    if (argc == 2 && !strcmp(argv[1], "fits"))
        return read_fits();
    if (argc == 2 && !strcmp(argv[1], "jpeg"))
        return read_jpeg();
    return 2;
}

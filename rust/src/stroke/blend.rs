#[inline]
pub(super) fn divide_255(value: u32) -> u32 {
    (value + 127) / 255
}

#[inline]
pub(crate) fn blend(destination: [u8; 4], source: [u8; 4], coverage: u8, erase: bool) -> [u8; 4] {
    let sa = divide_255(source[3] as u32 * coverage as u32);

    let da = destination[3] as u32;

    if erase {
        let alpha = divide_255(da * (255 - sa));

        if alpha == 0 {
            return [0; 4];
        }

        return [destination[0], destination[1], destination[2], alpha as u8];
    }

    if sa == 255 {
        return [source[0], source[1], source[2], 255];
    }

    if sa == 0 {
        return destination;
    }

    let retained = da * (255 - sa);
    let denominator = sa * 255 + retained;

    if denominator == 0 {
        return [0; 4];
    }

    let mut output = [0u8; 4];

    for channel in 0..3 {
        let numerator = source[channel] as u32 * sa * 255 + destination[channel] as u32 * retained;

        output[channel] = ((numerator + denominator / 2) / denominator) as u8;
    }

    output[3] = divide_255(denominator) as u8;

    output
}

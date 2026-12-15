// SPDX-License-Identifier: GPL-3.0-or-later
// Intel HEX → flat image starting at address 0. Gaps are filled with 0xFF (erased flash).

export function parseIntelHex(text, maxSize) {
  const image = new Uint8Array(maxSize).fill(0xff);
  let base = 0;
  let end = 0;
  const lines = text.split(/\r?\n/);
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n].trim();
    if (!line) continue;
    if (line[0] !== ':' || line.length < 11 || line.length % 2 === 0) {
      throw new Error(`HEX line ${n + 1}: not an Intel HEX record`);
    }
    const bytes = [];
    for (let i = 1; i < line.length; i += 2) {
      const b = parseInt(line.slice(i, i + 2), 16);
      if (Number.isNaN(b)) throw new Error(`HEX line ${n + 1}: bad digit`);
      bytes.push(b);
    }
    const [len, hi, lo, type] = bytes;
    if (bytes.length !== len + 5) throw new Error(`HEX line ${n + 1}: wrong length`);
    if (bytes.reduce((s, b) => s + b, 0) & 0xff) throw new Error(`HEX line ${n + 1}: bad checksum`);
    const data = bytes.slice(4, 4 + len);
    switch (type) {
      case 0x00: {
        const addr = base + ((hi << 8) | lo);
        if (addr + len > maxSize) {
          throw new Error(`firmware does not fit: data at 0x${addr.toString(16)} is past ${maxSize} bytes`);
        }
        image.set(data, addr);
        end = Math.max(end, addr + len);
        break;
      }
      case 0x01:
        return image.slice(0, end);
      case 0x02:
        base = ((data[0] << 8) | data[1]) << 4;
        break;
      case 0x04:
        base = ((data[0] << 8) | data[1]) << 16;
        break;
      default: // 0x03 / 0x05: start address, not needed
        break;
    }
  }
  throw new Error('HEX file has no end record');
}

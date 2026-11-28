/**
 * 图标派生脚本（CommonJS）。
 *
 * 唯一事实来源是 src-tauri/icons/raindrops.svg（矢量母版，与派生产物同目录，
 * 方便直接修改）：先以高密度光栅化出一张 1024×1024 主图（icon.png），再从主图
 * 缩放派生所有 PNG 尺寸，并把 PNG 数据分别打包成 Windows 的 .ico 与 macOS 的
 * .icns 容器。全程只依赖 sharp，跨平台且可重复执行。
 *
 * 用法：pnpm icons
 */
const path = require('node:path');
const fs = require('node:fs/promises');
const sharp = require('sharp');

const ROOT = path.resolve(__dirname, '..');
const SOURCE = path.join(ROOT, 'src-tauri', 'icons', 'raindrops.svg');
const OUT = path.join(ROOT, 'src-tauri', 'icons');

// 主图尺寸：SVG 以 4× 密度渲染后缩小，得到边缘干净的高精度主图。
const MASTER = 1024;
const DENSITY = 288; // 72 dpi × 4

// Tauri 需要的基础 PNG 尺寸。
const PNG_SIZES = [32, 128, 256];
// Windows Store / 磁贴所需尺寸。
const SQUARE_SIZES = [30, 44, 71, 89, 107, 142, 150, 284, 310];
const STORE_SIZE = 50;

// 写入辅助：ICNS 用大端，ICO 用小端。
function be32(n) {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n, 0);
  return b;
}
function le16(n) {
  const b = Buffer.alloc(2);
  b.writeUInt16LE(n, 0);
  return b;
}
function le32(n) {
  const b = Buffer.alloc(4);
  b.writeUInt32LE(n, 0);
  return b;
}

/** 把若干 PNG 打包成 ICO（PNG 压缩条目，现代 Windows 均支持）。 */
function buildIco(entries) {
  // entries: [{ size, data }]
  const header = Buffer.concat([le16(0), le16(1), le16(entries.length)]);
  const DIRECTORY = 16;
  let offset = header.length + DIRECTORY * entries.length;
  const dirs = [];
  const blobs = [];
  for (const { size, data } of entries) {
    const dim = size === 256 ? 0 : size; // 0 表示 256
    dirs.push(
      Buffer.concat([
        Buffer.from([dim, dim, 0, 0]),
        le16(1), // planes
        le16(32), // bit count
        le32(data.length),
        le32(offset),
      ])
    );
    blobs.push(data);
    offset += data.length;
  }
  return Buffer.concat([header, ...dirs, ...blobs]);
}

/** 把若干 PNG 打包成 ICNS（PNG 条目，macOS 10.7+ 支持）。 */
function buildIcns(entries) {
  // entries: [{ type, data }]，type 为 4 字节 OSType
  const chunks = entries.map(({ type, data }) => {
    if (Buffer.byteLength(type) !== 4) throw new Error(`ICNS 类型必须为 4 字节: ${type}`);
    return Buffer.concat([Buffer.from(type, 'ascii'), be32(data.length + 8), data]);
  });
  const body = Buffer.concat(chunks);
  return Buffer.concat([Buffer.from('icns', 'ascii'), be32(body.length + 8), body]);
}

async function main() {
  await fs.mkdir(OUT, { recursive: true });
  await fs.access(SOURCE);

  // 1) 高密度光栅化为高精度主图。
  const master = await sharp(SOURCE, { density: DENSITY }).resize(MASTER, MASTER).png().toBuffer();
  await fs.writeFile(path.join(OUT, 'icon.png'), master);

  // 缩放函数：从主图（而非 SVG）派生，保证所有尺寸视觉一致。
  const resize = size => sharp(master).resize(size, size).png().toBuffer();

  // 2) 基础 PNG 尺寸。
  for (const size of PNG_SIZES) {
    const name = size === 256 ? '128x128@2x.png' : `${size}x${size}.png`;
    await fs.writeFile(path.join(OUT, name), await resize(size));
  }

  // 3) Windows Store 磁贴。
  for (const size of SQUARE_SIZES) {
    await fs.writeFile(path.join(OUT, `Square${size}x${size}Logo.png`), await resize(size));
  }
  await fs.writeFile(path.join(OUT, 'StoreLogo.png'), await resize(STORE_SIZE));

  // 4) ICO：包含 16/32/48/64/128/256 多尺寸。
  const icoSizes = [16, 32, 48, 64, 128, 256];
  const icoEntries = [];
  for (const size of icoSizes) icoEntries.push({ size, data: await resize(size) });
  await fs.writeFile(path.join(OUT, 'icon.ico'), buildIco(icoEntries));

  // 5) ICNS：PNG 条目覆盖常见 retina 档位。
  const icnsMap = [
    ['icp4', 16],
    ['icp5', 32],
    ['icp6', 64],
    ['ic07', 128],
    ['ic08', 256],
    ['ic09', 512],
    ['ic10', 1024],
    ['ic11', 64],
    ['ic12', 128],
    ['ic13', 512],
  ];
  const icnsEntries = [];
  for (const [type, size] of icnsMap) icnsEntries.push({ type, data: await resize(size) });
  await fs.writeFile(path.join(OUT, 'icon.icns'), buildIcns(icnsEntries));

  const files = await fs.readdir(OUT);
  console.log(`图标派生完成：${files.length} 个文件 → ${path.relative(ROOT, OUT)}`);
}

main().catch(error => {
  console.error('图标派生失败:', error);
  process.exit(1);
});

// Reads the release's archives in memory (P2's plan, 2.8): tar, gzip and
// zip. A .gem is a tar holding metadata.gz and data.tar.gz; a .crate and an
// npm .tgz are gzipped tars; a .whl is a zip, its members stored or
// deflated. Anything else in an archive (a link, a long-name or pax record,
// another compression) is refused, never skipped: every file list nmax
// ships keeps its paths under tar's 100-byte name field.

import { gunzipSync, inflateRawSync } from "node:zlib";

/** One regular file of an archive: its path inside it and its bytes. */
export type Member = { readonly path: string; readonly bytes: Uint8Array };

const latin1 = new TextDecoder("latin1");
const utf8 = new TextDecoder("utf-8");

const cString = (block: Uint8Array, start: number, length: number): string => {
  const raw = block.subarray(start, start + length);
  const end = raw.indexOf(0);
  return latin1.decode(end === -1 ? raw : raw.subarray(0, end));
};

const octal = (block: Uint8Array, start: number, length: number): number => {
  const text = cString(block, start, length).trim();
  if (!/^[0-7]*$/.test(text)) throw new Error(`tar: bad size field "${text}"`);
  return text === "" ? 0 : Number.parseInt(text, 8);
};

// POSIX ustar ("ustar\0") splits a long path into prefix and name; GNU
// headers ("ustar  ", as cargo writes) hold other fields at the prefix's
// offset.
const headerPath = (block: Uint8Array): string => {
  const name = cString(block, 0, 100);
  const posix = latin1.decode(block.subarray(257, 263)) === "ustar\0";
  const prefix = posix ? cString(block, 345, 155) : "";
  return prefix === "" ? name : `${prefix}/${name}`;
};

const FILE = new Set(["0", "\0"]);
const DIRECTORY = "5";

/** The regular files of a tar, in order; directories are skipped. */
export const untar = (bytes: Uint8Array): readonly Member[] => {
  const members: Member[] = [];
  let at = 0;
  while (at + 512 <= bytes.length) {
    const block = bytes.subarray(at, at + 512);
    if (block.every((b) => b === 0)) return members;
    const size = octal(block, 124, 12);
    const type = String.fromCharCode(block[156] as number);
    const path = headerPath(block);
    const body = bytes.subarray(at + 512, at + 512 + size);
    if (body.length !== size) throw new Error(`tar: ${path} is truncated`);
    at += 512 + Math.ceil(size / 512) * 512;
    if (FILE.has(type)) members.push({ path, bytes: body });
    else if (type !== DIRECTORY) throw new Error(`tar: ${path} has type '${type}', not a file or directory`);
  }
  throw new Error("tar: no end-of-archive blocks");
};

export const gunzip = (bytes: Uint8Array): Uint8Array => new Uint8Array(gunzipSync(bytes));

const u16 = (b: Uint8Array, at: number): number => (b[at] as number) | ((b[at + 1] as number) << 8);
const u32 = (b: Uint8Array, at: number): number => (u16(b, at) | (u16(b, at + 2) << 16)) >>> 0;

const endOfDirectory = (bytes: Uint8Array): number => {
  for (let i = bytes.length - 22; i >= Math.max(0, bytes.length - 22 - 65535); i--) {
    if (u32(bytes, i) === 0x06054b50) return i;
  }
  throw new Error("zip: no end of central directory");
};

const STORED = 0;
const DEFLATED = 8;

const zipData = (bytes: Uint8Array, path: string, local: number, method: number, size: number): Uint8Array => {
  if (u32(bytes, local) !== 0x04034b50) throw new Error(`zip: ${path} has no local header`);
  const start = local + 30 + u16(bytes, local + 26) + u16(bytes, local + 28);
  const raw = bytes.subarray(start, start + size);
  if (method === STORED) return raw;
  if (method === DEFLATED) return new Uint8Array(inflateRawSync(raw));
  throw new Error(`zip: ${path} uses compression method ${method}`);
};

/** The files of a zip, read through its central directory; directories are skipped. */
export const unzip = (bytes: Uint8Array): readonly Member[] => {
  const end = endOfDirectory(bytes);
  const members: Member[] = [];
  let at = u32(bytes, end + 16);
  for (let n = u16(bytes, end + 10); n > 0; n--) {
    if (u32(bytes, at) !== 0x02014b50) throw new Error("zip: bad central directory entry");
    const nameLength = u16(bytes, at + 28);
    const path = utf8.decode(bytes.subarray(at + 46, at + 46 + nameLength));
    if (!path.endsWith("/")) {
      members.push({ path, bytes: zipData(bytes, path, u32(bytes, at + 42), u16(bytes, at + 10), u32(bytes, at + 20)) });
    }
    at += 46 + nameLength + u16(bytes, at + 30) + u16(bytes, at + 32);
  }
  return members;
};

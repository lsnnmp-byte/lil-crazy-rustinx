const { inflateRawSync } = require("node:zlib");

const END_OF_CENTRAL_DIRECTORY = 0x06054b50;
const CENTRAL_DIRECTORY_ENTRY = 0x02014b50;
const LOCAL_FILE_HEADER = 0x04034b50;
const MAX_PROJECT_JSON_SIZE = 4 * 1024 * 1024;

function findEndOfCentralDirectory(buffer) {
  const searchStart = Math.max(0, buffer.length - 65_557);
  for (let offset = buffer.length - 22; offset >= searchStart; offset -= 1) {
    if (buffer.readUInt32LE(offset) === END_OF_CENTRAL_DIRECTORY) return offset;
  }
  return -1;
}

function isScratchProject(buffer) {
  if (!Buffer.isBuffer(buffer) || buffer.length < 22 || buffer.length > MAX_PROJECT_JSON_SIZE) return false;
  const endOffset = findEndOfCentralDirectory(buffer);
  if (endOffset < 0 || buffer.readUInt16LE(endOffset + 4) !== 0 || buffer.readUInt16LE(endOffset + 6) !== 0) return false;

  const entryCount = buffer.readUInt16LE(endOffset + 10);
  let entryOffset = buffer.readUInt32LE(endOffset + 16);
  let projectEntry;
  for (let index = 0; index < entryCount; index += 1) {
    if (entryOffset + 46 > buffer.length || buffer.readUInt32LE(entryOffset) !== CENTRAL_DIRECTORY_ENTRY) return false;
    const method = buffer.readUInt16LE(entryOffset + 10);
    const compressedSize = buffer.readUInt32LE(entryOffset + 20);
    const uncompressedSize = buffer.readUInt32LE(entryOffset + 24);
    const nameLength = buffer.readUInt16LE(entryOffset + 28);
    const extraLength = buffer.readUInt16LE(entryOffset + 30);
    const commentLength = buffer.readUInt16LE(entryOffset + 32);
    const localOffset = buffer.readUInt32LE(entryOffset + 42);
    const nameStart = entryOffset + 46;
    if (nameStart + nameLength > buffer.length) return false;
    const name = buffer.toString("utf8", nameStart, nameStart + nameLength);
    if (name === "project.json") projectEntry = { method, compressedSize, uncompressedSize, localOffset };
    entryOffset = nameStart + nameLength + extraLength + commentLength;
  }
  if (!projectEntry || projectEntry.uncompressedSize > MAX_PROJECT_JSON_SIZE) return false;

  const { localOffset, compressedSize, method, uncompressedSize } = projectEntry;
  if (localOffset + 30 > buffer.length || buffer.readUInt32LE(localOffset) !== LOCAL_FILE_HEADER) return false;
  const dataOffset = localOffset + 30 + buffer.readUInt16LE(localOffset + 26) + buffer.readUInt16LE(localOffset + 28);
  if (dataOffset + compressedSize > buffer.length) return false;
  const compressed = buffer.subarray(dataOffset, dataOffset + compressedSize);
  let jsonBytes;
  try {
    if (method === 0) jsonBytes = compressed;
    else if (method === 8) jsonBytes = inflateRawSync(compressed, { maxOutputLength: MAX_PROJECT_JSON_SIZE });
    else return false;
    if (jsonBytes.length !== uncompressedSize) return false;
    const project = JSON.parse(jsonBytes.toString("utf8"));
    return Array.isArray(project.targets) && project.targets.some((target) => target && target.isStage);
  } catch {
    return false;
  }
}

module.exports = { isScratchProject };

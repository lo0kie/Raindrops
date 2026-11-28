// 前后端命令契约检查：扫描 Rust #[tauri::command] 与前端 invoke 字面量调用。
// 捕获命令未注册、必填参数缺失、参数名拼错等问题；出错时 exit 1。
import { readdir, readFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const rootPath = fileURLToPath(new URL('..', import.meta.url));
const rustRoot = join(rootPath, 'src-tauri', 'src');
const frontendRoot = join(rootPath, 'src');

/** Tauri 自行注入、前端不需要传的参数类型 */
const INJECTED_PARAM = /^(?:tauri::)?(?:State|AppHandle|Window|WebviewWindow|Webview|Request)\b/;

/**
 * 递归收集目录下符合条件的文件。
 * @param {string} dir - 起始目录
 * @param {(name: string) => boolean} keep - 文件过滤条件
 * @returns {Promise<string[]>} 匹配的绝对路径列表
 */
async function walk(dir, keep) {
  const files = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) files.push(...(await walk(path, keep)));
    else if (keep(entry.name)) files.push(path);
  }
  return files;
}

/**
 * 按顶层逗号切分 Rust 参数列表；只跟踪括号深度，不把生命周期撇号当字符串。
 * @param {string} text - 参数列表文本
 * @returns {string[]} 各参数片段
 */
function splitRustParams(text) {
  const parts = [];
  let start = 0;
  let depth = 0;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(' || char === '<' || char === '[') depth += 1;
    else if (char === ')' || char === '>' || char === ']') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map(part => part.trim()).filter(Boolean);
}

/**
 * 找到与指定左括号匹配的右括号位置，跳过字符串与转义。
 * @param {string} text - 待扫描文本
 * @param {number} openIndex - 左括号下标
 * @param {string} openChar - 左括号字符
 * @param {string} closeChar - 右括号字符
 * @returns {number} 匹配的右括号下标，找不到时为 -1
 */
function findClosing(text, openIndex, openChar, closeChar) {
  let depth = 0;
  let quote = null;
  for (let index = openIndex; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === '\\') index += 1;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === "'" || char === '"' || char === '`') quote = char;
    else if (char === openChar) depth += 1;
    else if (char === closeChar) {
      depth -= 1;
      if (depth === 0) return index;
    }
  }
  return -1;
}

/**
 * 找到 Rust 函数参数列表的右括号；类型中的泛型尖括号也计入深度。
 * @param {string} text - Rust 源码
 * @param {number} openIndex - 参数列表左括号下标
 * @returns {number} 匹配的右括号下标，找不到时为 -1
 */
function findRustClosing(text, openIndex) {
  let depth = 0;
  for (let index = openIndex; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(' || char === '<' || char === '[') depth += 1;
    else if (char === ')' || char === '>' || char === ']') {
      depth -= 1;
      if (char === ')' && depth === 0) return index;
    }
  }
  return -1;
}

/**
 * 把 snake_case 参数名转成 Tauri 前端使用的 camelCase。
 * @param {string} name - Rust 参数名
 * @returns {string} camelCase 参数名
 */
function toCamelCase(name) {
  return name.replace(/_([a-z0-9])/g, (_, char) => char.toUpperCase());
}

/**
 * 扫描 Rust 源码，收集所有 #[tauri::command] 的参数契约。
 * @returns {Promise<Map<string, { required: Set<string>, optional: Set<string> }>>} 命令名到参数集合
 */
async function collectRustCommands() {
  const files = await walk(rustRoot, name => name.endsWith('.rs'));
  const commands = new Map();
  const commandPattern = /#\[tauri::command(?:\s*\([^\]]*\))?\]\s*pub\s+(?:async\s+)?fn\s+([a-z0-9_]+)\s*\(/g;
  for (const file of files) {
    const source = await readFile(file, 'utf8');
    for (const match of source.matchAll(commandPattern)) {
      const name = match[1];
      const openIndex = match.index + match[0].length - 1;
      const closeIndex = findRustClosing(source, openIndex);
      if (closeIndex === -1) continue;
      const required = new Set();
      const optional = new Set();
      for (const param of splitRustParams(source.slice(openIndex + 1, closeIndex))) {
        const colon = param.indexOf(':');
        if (colon === -1) continue;
        const paramName = param
          .slice(0, colon)
          .trim()
          .replace(/^mut\s+/, '');
        const paramType = param.slice(colon + 1).trim();
        if (!paramName || INJECTED_PARAM.test(paramType)) continue;
        const isOptional = /^(?:core::|std::)?option::Option\s*</.test(paramType);
        (isOptional ? optional : required).add(toCamelCase(paramName));
      }
      commands.set(name, { required, optional });
    }
  }
  return commands;
}

/**
 * 从 lib.rs 的 generate_handler![...] 读取已注册命令。
 * @returns {Promise<Set<string>>} 已注册命令名集合
 */
async function collectRegisteredCommands() {
  const source = await readFile(join(rustRoot, 'lib.rs'), 'utf8');
  const block = source.match(/generate_handler!\[([\s\S]*?)\]\)/);
  if (!block) return new Set();
  return new Set(
    block[1]
      .split(',')
      .map(item => item.trim().split('::').pop())
      .filter(name => /^[a-z0-9_]+$/.test(name))
  );
}

/**
 * 按顶层逗号切分 TS 文本，正确跳过字符串、函数调用与嵌套结构。
 * @param {string} text - 待切分文本
 * @returns {string[]} 顶层片段
 */
function splitTopLevel(text) {
  const parts = [];
  let start = 0;
  let depth = 0;
  let quote = null;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === '\\') index += 1;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === "'" || char === '"' || char === '`') quote = char;
    else if (char === '(' || char === '[' || char === '{') depth += 1;
    else if (char === ')' || char === ']' || char === '}') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map(part => part.trim()).filter(Boolean);
}

/**
 * 解析 invoke 调用的第二个参数对象字面量，提取属性名。
 * @param {string} args - invoke 括号内的完整参数文本
 * @param {string} literal - 已匹配的命令字符串字面量
 * @returns {{ keys: Set<string>, dynamic: boolean }} 属性名集合与是否含动态写法
 */
function parseInvokeArgs(args, literal) {
  const literalIndex = args.indexOf(literal);
  const afterLiteral = args.slice(literalIndex + literal.length).trim();
  if (!afterLiteral.startsWith(',')) return { keys: new Set(), dynamic: false };
  const rest = afterLiteral.slice(1).trim();
  if (!rest.startsWith('{')) return { keys: new Set(), dynamic: true };
  const closeIndex = findClosing(rest, 0, '{', '}');
  if (closeIndex === -1) return { keys: new Set(), dynamic: true };
  const inner = rest.slice(1, closeIndex);
  const keys = new Set();
  let dynamic = false;
  for (const property of splitTopLevel(inner)) {
    if (property.startsWith('...')) {
      dynamic = true;
      continue;
    }
    const keyMatch = property.match(/^([A-Za-z_$][\w$]*)\s*(?::|$)/);
    if (keyMatch) keys.add(keyMatch[1]);
    else dynamic = true;
  }
  return { keys, dynamic };
}

const commands = await collectRustCommands();
const registered = await collectRegisteredCommands();
const files = await walk(frontendRoot, name => /\.(ts|vue)$/.test(name));
const invokePattern = /\binvoke\b\s*(?:<[^()]*>)?\s*\(\s*(['"])([a-z0-9_]+)\1/g;

let callCount = 0;
let skipped = 0;
const errors = [];

for (const file of files) {
  const source = await readFile(file, 'utf8');
  const rel = relative(rootPath, file).replaceAll('\\', '/');
  for (const match of source.matchAll(invokePattern)) {
    callCount += 1;
    const command = match[2];
    const line = source.slice(0, match.index).split('\n').length;
    const openIndex = match.index + match[0].lastIndexOf('(');
    const closeIndex = findClosing(source, openIndex, '(', ')');
    if (closeIndex === -1) {
      errors.push(`${rel}:${line} 无法解析 invoke('${command}') 的参数`);
      continue;
    }
    const literal = `${match[1]}${command}${match[1]}`;
    const { keys, dynamic } = parseInvokeArgs(source.slice(openIndex + 1, closeIndex), literal);
    if (dynamic) {
      skipped += 1;
      continue;
    }

    const contract = commands.get(command);
    if (!contract) {
      errors.push(`${rel}:${line} 调用了不存在的命令 ${command}`);
      continue;
    }
    if (!registered.has(command)) {
      errors.push(`${rel}:${line} 命令 ${command} 未在 generate_handler 中注册`);
    }
    const declared = new Set([...contract.required, ...contract.optional]);
    for (const key of keys) {
      if (!declared.has(key)) errors.push(`${rel}:${line} 命令 ${command} 没有参数 ${key}`);
    }
    for (const param of contract.required) {
      if (!keys.has(param)) errors.push(`${rel}:${line} 命令 ${command} 缺少必填参数 ${param}`);
    }
  }
}

if (errors.length > 0) {
  for (const error of errors) console.error(error);
  console.error(`命令契约检查失败：${errors.length} 个问题`);
  process.exit(1);
}

const skippedNote = skipped > 0 ? `，跳过 ${skipped} 个动态参数调用` : '';
console.log(`command contract check passed (${commands.size} commands, ${callCount} invoke calls${skippedNote})`);

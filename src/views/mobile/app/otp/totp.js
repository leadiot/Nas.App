/** 与 Nas.Android com.scm.utils.TotpUtils 对齐的 WebCrypto 实现。 */

const BASE32_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

export function base32Decode(input) {
  const text = String(input ?? "")
    .toUpperCase()
    .replace(/=+$/, "")
    .replace(/\s/g, "");
  if (!text) {
    return new Uint8Array();
  }

  let bits = 0;
  let value = 0;
  const output = [];
  for (const char of text) {
    const index = BASE32_ALPHABET.indexOf(char);
    if (index < 0) {
      throw new Error("invalid base32");
    }
    value = (value << 5) | index;
    bits += 5;
    if (bits >= 8) {
      output.push((value >>> (bits - 8)) & 0xff);
      bits -= 8;
    }
  }
  return new Uint8Array(output);
}

function algorithmName(algorithm) {
  if (Number(algorithm) === 2) {
    return "SHA-256";
  }
  if (Number(algorithm) === 3) {
    return "SHA-512";
  }
  return "SHA-1";
}

/** 密钥校验：仅允许 A-Z 与 2-7，且解出的字节不能为空（对齐原生 save 的校验）。 */
export function isValidSecret(input) {
  const text = String(input ?? "")
    .toUpperCase()
    .replace(/\s/g, "")
    .replace(/=+$/, "");
  if (!/^[A-Z2-7]+$/.test(text)) {
    return false;
  }
  try {
    return base32Decode(text).length > 0;
  } catch {
    return false;
  }
}

/** 原生 TotpUtils.formatCode：长度不小于 4 时在中间插一个空格。 */
export function formatCode(code) {
  const text = String(code ?? "");
  if (text.length < 4) {
    return text;
  }
  const half = Math.floor(text.length / 2);
  return `${text.slice(0, half)} ${text.slice(half)}`;
}

export function parseOtpAuthUri(uri) {
  try {
    const url = new URL(String(uri ?? "").trim());
    if (url.protocol !== "otpauth:") {
      return null;
    }
    // 原生只接受 totp 类型，hotp 等其它 host 直接判为无法识别。
    const host = url.hostname.toLowerCase();
    if (host && host !== "totp") {
      return null;
    }
    const secret = (url.searchParams.get("secret") || "").toUpperCase().replace(/\s/g, "");
    if (!secret) {
      return null;
    }
    const label = decodeURIComponent(url.pathname.replace(/^\//, ""));
    const [issuerFromLabel, account] = label.includes(":") ? label.split(/:(.*)/s) : ["", label];
    const params = url.searchParams;
    const algorithmText = String(params.get("algorithm") || "SHA1").toUpperCase();
    const digitsParam = Number(params.get("digits") || 6);
    const periodParam = Number(params.get("period") || 30);
    return {
      issuer: (params.get("issuer") || issuerFromLabel || "").trim(),
      account: (account || "").trim(),
      secret,
      algorithm: algorithmText === "SHA256" ? 2 : algorithmText === "SHA512" ? 3 : 1,
      digits: digitsParam === 6 || digitsParam === 8 ? digitsParam : 6,
      period: periodParam >= 1 ? periodParam : 30,
    };
  } catch {
    return null;
  }
}

/** 生成 6/8 位 TOTP；时间戳按毫秒传入，默认取当前时间。 */
export async function generateCode(item, now = Date.now()) {
  let secret;
  try {
    secret = base32Decode(item.secret);
  } catch {
    return "------";
  }
  if (!secret.length) {
    return "------";
  }

  const period = Number(item.period || 30);
  const digits = Number(item.digits || 6);
  const counter = Math.floor(now / 1000 / period);
  const buffer = new ArrayBuffer(8);
  const view = new DataView(buffer);
  view.setUint32(0, Math.floor(counter / 0x100000000), false);
  view.setUint32(4, counter >>> 0, false);

  const crypto = globalThis.crypto;
  if (!crypto?.subtle) {
    return "------";
  }
  const key = await crypto.subtle.importKey("raw", secret, { name: "HMAC", hash: algorithmName(item.algorithm) }, false, ["sign"]);
  const signature = new Uint8Array(await crypto.subtle.sign("HMAC", key, buffer));
  const offset = signature[signature.length - 1] & 0x0f;
  const binary =
    ((signature[offset] & 0x7f) << 24) |
    (signature[offset + 1] << 16) |
    (signature[offset + 2] << 8) |
    signature[offset + 3];
  const code = String(binary % 10 ** digits).padStart(digits, "0");
  return code;
}

export function remainingSeconds(item, now = Date.now()) {
  const period = Number(item.period || 30);
  return period - (Math.floor(now / 1000) % period);
}

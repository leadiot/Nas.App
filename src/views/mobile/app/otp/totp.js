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

export function parseOtpAuthUri(uri) {
  try {
    const url = new URL(String(uri ?? ""));
    if (url.protocol !== "otpauth:") {
      return null;
    }
    const secret = url.searchParams.get("secret");
    if (!secret) {
      return null;
    }
    const label = decodeURIComponent(url.hostname === "totp" ? "" : url.pathname.slice(1));
    const [issuerFromLabel, account] = label.includes(":") ? label.split(/:(.*)/s) : ["", label];
    const params = url.searchParams;
    return {
      issuer: params.get("issuer") || issuerFromLabel || "",
      account: account || "",
      secret: secret.trim(),
      algorithm: String(params.get("algorithm") || "SHA1").toUpperCase() === "SHA256" ? 2 : String(params.get("algorithm") || "SHA1").toUpperCase() === "SHA512" ? 3 : 1,
      digits: Number(params.get("digits") || 6),
      period: Number(params.get("period") || 30),
    };
  } catch {
    return null;
  }
}

/** 生成 6/8 位 TOTP；时间戳按毫秒传入，默认取当前时间。 */
export async function generateCode(item, now = Date.now()) {
  const secret = base32Decode(item.secret);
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

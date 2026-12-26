export default {
  "share.title": "文件分享",
  "share.myShares": "我的分享",
  "share.description": "生成局域网访问链接，设置可访问次数、有效期限与分享说明",

  "share.action.create": "分享",
  "share.action.copy": "复制链接",
  "share.action.open": "打开预览",
  "share.action.revoke": "撤销",

  "share.field.maxUses": "可访问次数",
  "share.field.maxUsesPlaceholder": "0 或留空表示不限",
  "share.field.expire": "有效期限",
  "share.field.customExpire": "自定义到期时间",
  "share.field.note": "分享说明（选填）",
  "share.field.notePlaceholder": "给被分享人看的说明，如内容、用途",

  "share.preset.day1": "1 天",
  "share.preset.day7": "7 天",
  "share.preset.day30": "30 天",
  "share.preset.forever": "永久",
  "share.preset.custom": "自定义",

  "share.hint.countRule": "每打开一次分享链接计一次，同一次打开内的预览与下载不重复计数。",
  "share.hint.noteRule": "此说明会显示在分享页面，所有拿到链接的人可见，请勿填写敏感信息。",
  "share.hint.lanOnly": "链接仅局域网内可访问，请发送给同一网络下的设备。",
  "share.hint.copySuccess": "链接已复制",
  "share.hint.created": "分享已创建",
  "share.hint.revoked": "已撤销所选分享",
  "share.hint.empty": "暂无分享记录",

  "share.confirm.revoke": "确定撤销选中的 {count} 条分享吗？撤销后链接立即失效。",

  "share.state.active": "有效",
  "share.state.expired": "已过期",
  "share.state.usedUp": "次数用尽",
  "share.state.revoked": "已撤销",
  "share.state.fileMissing": "文件已失效",

  "share.table.fileName": "文件名",
  "share.table.note": "分享说明",
  "share.table.visits": "访问次数",
  "share.table.downloads": "下载次数",
  "share.table.expire": "到期时间",
  "share.table.status": "状态",
  "share.table.created": "创建时间",

  "share.value.unlimited": "不限",
  "share.value.forever": "永久",
  "share.value.uses": "{used} / {max} 次",
  "share.value.usesUnlimited": "{used} 次（不限）",

  "share.error.invalidUses": "可访问次数需为 0 ~ 999999 的整数",
  "share.error.invalidExpire": "到期时间必须晚于当前时间",
  "share.error.invalidNote": "分享说明不能超过 200 字",
  "share.error.selectFile": "请先选择一个文件",
};

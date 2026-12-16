<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScScanner from "@/components/ScScanner.vue";

const open = ref(false);
const outcome = ref("");

// 演示用：模拟「成功 / 失败」两条路径。真机里 text 是解码出的二维码内容，
// verify 应解析并返回 null（成功关闭）或错误文案（显示并继续扫描）。
async function verifyDemo(text) {
  return outcome.value === "fail" ? "演示：识别失败，可继续扫描" : null;
}

function launch(mode) {
  outcome.value = mode;
  open.value = true;
}

const code = `<script setup>
import { ref } from "vue";
import ScScanner from "@/components/ScScanner.vue";

const open = ref(false);

// 返回 null = 识别成功（组件自动关闭）；返回字符串 = 错误文案（显示并恢复扫描）
async function verify(text) {
  const parsed = parseYourCode(text);       // 页面自行解析
  if (!parsed) return "二维码格式不正确";
  await save(parsed);                        // 页面自行校验 / 保存
  return null;
}
<\/script>

<template>
  <ScButton type="primary" @click="open = true">扫码</ScButton>
  <ScScanner v-model:open="open" :verify="verify" />
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel）；打开时自动启动相机，关闭时释放相机流" },
  { name: "verify", type: "(text) => Promise<string | null>", default: "必填", desc: "解码回调：返回 null 表示成功（自动关闭）；返回字符串表示错误文案（显示并延时恢复扫描）；抛异常同样按错误文案处理" },
  { name: "labels", type: "object", default: "{}", desc: "覆盖默认通用文案：hint / preparing / busy / unsupported" },
  { name: "@close", type: "event", default: "—", desc: "取景层关闭时触发（关闭按钮 / 返回键 / 识别成功均会触发）" },
];
</script>

<template>
  <ScExampleBlock
    title="ScScanner"
    description="移动端相机扫码取景层（平台专属）：全屏取景、扫描框、状态与错误提示、关闭语义、jsQR 解码循环与相机流生命周期全部内聚。组件不绑定业务，解码文本交给 verify 回调，由使用方决定如何解析 / 校验 / 保存——令牌页与绑定页共用同一实现。 gallery 内无法调用真机相机，下方按钮仅演示 verify 的成功 / 失败两条路径。"
    :code="code"
    :props-info="propsInfo"
  >
    <div style="display: flex; gap: 8px; flex-wrap: wrap">
      <ScButton type="primary" @click="launch('ok')">模拟识别成功</ScButton>
      <ScButton @click="launch('fail')">模拟识别失败</ScButton>
    </div>
    <p style="margin-top: 8px; font-size: 12px">
      真机上会打开后置相机取景；此处仅演示回调结果：成功自动关闭，失败显示文案并继续扫描。
    </p>

    <ScScanner v-model:open="open" :verify="verifyDemo" />
  </ScExampleBlock>
</template>

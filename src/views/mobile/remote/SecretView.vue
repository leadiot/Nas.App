/**
 * 私密空间（移动端）：口令卡片解锁后进入原生文件列表。
 */
<script setup>
import { ref } from "vue";
import RemoteSpaceView from "@/views/mobile/remote/RemoteSpaceView.vue";
import SecretLockCard from "@/views/common/SecretLockCard.vue";

const locked = ref(true);
const token = ref("");

function onUnlocked(value) {
  token.value = value;
  locked.value = false;
}

function lock() {
  token.value = "";
  locked.value = true;
}
</script>

<template>
  <SecretLockCard v-if="locked" @unlocked="onUnlocked" />
  <RemoteSpaceView v-else space="secret" :secret="token" @unauthorized="lock" @lock="lock" />
</template>

import { computed, markRaw, reactive } from "vue";

const state = reactive({
  tabs: [],
  activeId: "",
});

let seq = 0;

export const tabStore = state;

export const activeTab = computed(
  () => state.tabs.find((tab) => tab.id === state.activeId) ?? null,
);

export function openTab(item) {
  if (!item) {
    return;
  }

  const existed = state.tabs.find((tab) => tab.key === item.key);
  if (existed) {
    state.activeId = existed.id;
    return;
  }

  const id = `tab-${++seq}`;
  state.tabs.push({
    id,
    key: item.key,
    titleKey: item.titleKey,
    component: markRaw(item.component),
    closable: item.closable !== false,
  });
  state.activeId = id;
}

export function closeTab(id) {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  if (index < 0 || !state.tabs[index].closable) {
    return;
  }

  state.tabs.splice(index, 1);
  if (state.activeId === id) {
    const next = state.tabs[index] ?? state.tabs[index - 1];
    state.activeId = next ? next.id : "";
  }
}

export function activateTab(id) {
  state.activeId = id;
}

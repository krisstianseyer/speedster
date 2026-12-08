<script setup lang="ts">
defineProps<{
  checked: boolean;
  label: string;
  disabled?: boolean;
}>();

const emit = defineEmits<{ change: [value: boolean] }>();
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-label="label"
    :aria-checked="checked"
    :disabled="disabled"
    class="relative h-[1.375rem] w-[2.375rem] shrink-0 rounded-full border transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-45"
    :class="checked ? 'border-accent bg-accent' : 'border-line bg-fill'"
    @click="emit('change', !checked)"
  >
    <span
      class="absolute top-1/2 h-4 w-4 -translate-y-1/2 rounded-full bg-panel shadow-sm transition-all duration-150"
      :class="checked ? 'left-[1.15rem]' : 'left-[0.14rem]'"
    />
  </button>
</template>

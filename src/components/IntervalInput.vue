<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { UNIT_OPTIONS, splitInterval } from "../lib/api";

const props = withDefaults(
  defineProps<{
    modelValue: number;
    min: number;
    disabled?: boolean;
    id?: string;
  }>(),
  { disabled: false, id: "interval" },
);

const emit = defineEmits<{ "update:modelValue": [value: number] }>();

const initial = splitInterval(props.modelValue);
const amount = ref(initial.value);
const unit = ref(initial.unit);

watch(
  () => props.modelValue,
  (value) => {
    const split = splitInterval(value);
    amount.value = split.value;
    unit.value = split.unit;
  },
);

const seconds = computed(() => Math.round(Number(amount.value) || 0) * unit.value);

function commit(): void {
  const next = Math.max(props.min, seconds.value);
  emit("update:modelValue", next);
  const split = splitInterval(next);
  amount.value = split.value;
  unit.value = split.unit;
}
</script>

<template>
  <div class="flex items-center gap-1.5">
    <input
      :id="id"
      v-model="amount"
      type="number"
      min="1"
      :disabled="disabled"
      aria-label="Interval amount"
      class="h-7 w-14 rounded-lg border border-line bg-panel px-1.5 text-right text-[0.74rem] tabnum text-ink outline-none transition-colors focus:border-accent-line disabled:bg-fill disabled:text-faint"
      @change="commit"
    />
    <select
      v-model="unit"
      :disabled="disabled"
      aria-label="Interval unit"
      class="h-7 rounded-lg border border-line bg-panel px-1.5 pr-5 text-[0.74rem] text-ink transition-colors disabled:bg-fill disabled:text-faint"
      @change="commit"
    >
      <option v-for="option in UNIT_OPTIONS" :key="option.seconds" :value="option.seconds">
        {{ option.label }}
      </option>
    </select>
  </div>
</template>

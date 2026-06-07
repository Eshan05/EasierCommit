<script lang="ts" setup>
import { ref, watch } from "vue";
import { Button } from "@/components/ui/button";
import {
  CalendarCell,
  CalendarCellTrigger,
  CalendarGrid,
  CalendarGridBody,
  CalendarGridHead,
  CalendarGridRow,
  CalendarHeadCell,
  CalendarHeader,
  CalendarHeading,
  CalendarNextButton,
  CalendarPrevButton,
} from "@/components/ui/calendar";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible";
import { ScrollArea } from "@/components/ui/scroll-area";
import { CalendarDate, getLocalTimeZone, today, type DateValue } from "@internationalized/date";
import { useTimeoutFn } from "@vueuse/core";
import { ChevronDown as LucideChevronDown } from "@lucide/vue";
import { CalendarRoot } from "reka-ui";

const todayDate = today(getLocalTimeZone());

const modelValue = defineModel<DateValue>({ default: () => today(getLocalTimeZone()) });

const years = Array.from({ length: 40 }, (_, i) => todayDate.year - 20 + i);

const getMonthName = (month: number) => {
  return new CalendarDate(todayDate.year, month, 1)
    .toDate(getLocalTimeZone())
    .toLocaleString("en-US", { month: "short" });
};

const isCurrentYear = (year: number) => {
  return year === modelValue.value.year;
};

const collapsibleOpen = ref(false);
const yearElements = new Map<number, HTMLElement>();

function setYearElement(year: number, el: unknown) {
  const element = el instanceof HTMLElement ? el : (el as { $el?: unknown } | null)?.$el;
  if (element instanceof HTMLElement) yearElements.set(year, element);
  else yearElements.delete(year);
}

const scrollToCurrentYear = () => {
  const currentYearElement = yearElements.get(modelValue.value.year);

  if (currentYearElement) {
    currentYearElement.scrollIntoView({
      behavior: "instant",
      block: "start",
    });
  }
};

const { start } = useTimeoutFn(scrollToCurrentYear, 0);

watch(collapsibleOpen, (isOpen) => {
  if (isOpen) {
    start();
  }
});

const selectMonth = (year: number, month: number) => {
  modelValue.value = new CalendarDate(year, month, modelValue.value.day);
  collapsibleOpen.value = false;
};
</script>
<template>
  <div>
    <CalendarRoot
      v-model="modelValue"
      v-slot="{ grid, weekDays }"
      data-slot="calendar"
      class="relative rounded-md border p-2">
      <CalendarHeader class="static flex w-full items-center justify-between px-0">
        <Collapsible v-model:open="collapsibleOpen">
          <CollapsibleTrigger asChild>
            <Button
              class="flex items-center gap-2 text-sm font-medium hover:bg-transparent [&[data-state=open]>svg]:rotate-180"
              variant="ghost"
              size="sm">
              <CalendarHeading class="flex-1" />
              <LucideChevronDown
                class="text-muted-foreground/80 hidden size-4 shrink-0 transition-transform duration-200"
                aria-hidden="true" />
            </Button>
          </CollapsibleTrigger>
          <CollapsibleContent class="bg-background absolute inset-x-0 top-15 bottom-0 z-20">
            <ScrollArea class="h-full">
              <Collapsible
                v-for="year in years"
                :key="year"
                :ref="(el) => setYearElement(year, el)"
                class="border-t px-2 py-1.5"
                :defaultOpen="isCurrentYear(year)"
                :data-year="year">
                <CollapsibleTrigger asChild>
                  <Button
                    variant="ghost"
                    size="sm"
                    class="flex w-full justify-start gap-2 text-sm font-medium hover:bg-transparent [&[data-state=open]>svg]:rotate-180">
                    <LucideChevronDown
                      class="text-muted-foreground/80 size-4 shrink-0 transition-transform duration-200"
                      aria-hidden="true" />
                    <span>{{ year }}</span>
                  </Button>
                </CollapsibleTrigger>
                <CollapsibleContent
                  class="data-[state=closed]:animate-collapsible-up data-[state=open]:animate-collapsible-down overflow-hidden px-3 py-1 text-sm transition-all">
                  <div class="grid grid-cols-3 gap-2">
                    <Button
                      v-for="month in 12"
                      :key="month"
                      :variant="modelValue.year === year && modelValue.month === month
                        ? 'default'
                        : 'outline'
                        "
                      size="sm"
                      class="h-7"
                      @click="selectMonth(year, month)">
                      {{ getMonthName(month) }}
                    </Button>
                  </div>
                </CollapsibleContent>
              </Collapsible>
            </ScrollArea>
          </CollapsibleContent>
        </Collapsible>
        <div class="flex items-center gap-1.5">
          <CalendarPrevButton class="size-5" />
          <CalendarNextButton class="size-5" />
        </div>
      </CalendarHeader>
      <div class="mt-4 flex flex-col gap-y-4 sm:flex-row sm:gap-x-4 sm:gap-y-0">
        <CalendarGrid v-for="month in grid" :key="month.value.toString()">
          <CalendarGridHead>
            <CalendarGridRow>
              <CalendarHeadCell v-for="day in weekDays" :key="day">
                {{ day }}
              </CalendarHeadCell>
            </CalendarGridRow>
          </CalendarGridHead>
          <CalendarGridBody>
            <CalendarGridRow
              v-for="(weekDates, index) in month.rows"
              :key="`weekDate-${index}`"
              class="mt-2 w-full">
              <CalendarCell
                v-for="weekDate in weekDates"
                :key="weekDate.toString()"
                :date="weekDate">
                <CalendarCellTrigger :day="weekDate" :month="month.value" />
              </CalendarCell>
            </CalendarGridRow>
          </CalendarGridBody>
        </CalendarGrid>
      </div>
    </CalendarRoot>
  </div>
</template>

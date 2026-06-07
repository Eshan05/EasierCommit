import type { InjectionKey } from "vue"

export interface InputGroupContext {
  setControl: (control: unknown) => void
  focusControl: () => void
}

export const inputGroupContextKey = Symbol("input-group") as InjectionKey<InputGroupContext>

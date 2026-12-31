import { Eye, EyeOff } from "lucide-react"
import { useState } from "react"

import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group"
import { useT } from "@/i18n"

/** Parol (yoki maxfiy kalit) maydoni: ko'z tugmasi matnni ko'rsatadi va yashiradi */
export function PasswordInput(props: Omit<React.ComponentProps<"input">, "type">) {
  const t = useT()
  const [visible, setVisible] = useState(false)
  const label = visible ? t.common.hidePassword : t.common.showPassword
  return (
    <InputGroup>
      <InputGroupInput {...props} type={visible ? "text" : "password"} />
      <InputGroupAddon align="inline-end">
        <InputGroupButton size="icon-xs" aria-label={label} title={label} aria-pressed={visible} onClick={() => setVisible((v) => !v)}>
          {visible ? <EyeOff /> : <Eye />}
        </InputGroupButton>
      </InputGroupAddon>
    </InputGroup>
  )
}

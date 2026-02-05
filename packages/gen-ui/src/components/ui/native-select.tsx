import * as React from "react"

import { cn } from "@/lib/utils"

export interface NativeSelectProps
  extends Omit<React.SelectHTMLAttributes<HTMLSelectElement>, 'size'> {
  selectSize?: "sm" | "default"
}

const NativeSelect = React.forwardRef<HTMLSelectElement, NativeSelectProps>(
  ({ className, selectSize = "default", children, ...props }, ref) => {
    return (
      <select
        className={cn(
          "border-border bg-background text-foreground focus-visible:border-primary focus-visible:ring-primary/50 flex w-fit items-center rounded-md border px-2 py-1 text-sm shadow-xs transition-[color,box-shadow] outline-none focus-visible:ring-[3px] disabled:cursor-not-allowed disabled:opacity-50",
          selectSize === "sm" && "h-7 text-xs",
          selectSize === "default" && "h-8",
          className
        )}
        ref={ref}
        {...props}
      >
        {children}
      </select>
    )
  }
)
NativeSelect.displayName = "NativeSelect"

export { NativeSelect }

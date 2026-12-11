import { useResolvedTheme } from "@/lib/appTheme"
import { Toaster as Sonner, type ToasterProps } from "sonner"
import { CircleCheckIcon, InfoIcon, TriangleAlertIcon, OctagonXIcon, Loader2Icon } from "lucide-react"

const statusVars = (type: string, token: string) => ({
  [`--${type}-bg`]: `color-mix(in srgb, var(--${token}) 10%, var(--popover))`,
  [`--${type}-border`]: `color-mix(in srgb, var(--${token}) 30%, var(--popover))`,
  [`--${type}-text`]: `var(--${token})`,
})

const Toaster = ({ ...props }: ToasterProps) => {
  const theme = useResolvedTheme()
  return (
    <Sonner
      theme={theme}
      className="toaster group"
      icons={{
        success: (
          <CircleCheckIcon className="size-4" />
        ),
        info: (
          <InfoIcon className="size-4" />
        ),
        warning: (
          <TriangleAlertIcon className="size-4" />
        ),
        error: (
          <OctagonXIcon className="size-4" />
        ),
        loading: (
          <Loader2Icon className="size-4 animate-spin" />
        ),
      }}
      style={
        {
          "--normal-bg": "var(--popover)",
          "--normal-text": "var(--popover-foreground)",
          "--normal-border": "var(--border)",
          "--border-radius": "var(--radius)",
          // `richColors` with the theme's status colors instead of sonner's own
          ...statusVars("success", "success"),
          ...statusVars("error", "destructive"),
          ...statusVars("warning", "warning"),
          ...statusVars("info", "info"),
        } as React.CSSProperties
      }
      toastOptions={{
        classNames: {
          toast: "cn-toast",
        },
      }}
      {...props}
    />
  )
}

export { Toaster }

import { isAxiosError } from "axios"
import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { RouterProvider, createRouter } from "@tanstack/react-router"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import { ThemeProvider } from "@/components/theme-provider"
import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import { I18nProvider } from "@/i18n"
import "./index.css"
import { routeTree } from "./routeTree.gen"

const queryClient = new QueryClient({ defaultOptions: {
    // 429 da qayta urinilmaydi: har urinish ham limitga sanaladi
    queries: { retry: (count, error) => count < 1 && !(isAxiosError(error) && error.response?.status === 429), staleTime: 15_000 },
  },
 })
const router = createRouter({ routeTree, context: { queryClient }, defaultPreload: "intent" })

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router
  }
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <I18nProvider>
      <ThemeProvider>
        <TooltipProvider>
          <QueryClientProvider client={queryClient}>
            <RouterProvider router={router} />
            <Toaster richColors position="top-right" />
          </QueryClientProvider>
        </TooltipProvider>
      </ThemeProvider>
    </I18nProvider>
  </StrictMode>,
)

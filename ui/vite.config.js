import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
export default {
  optimizeDeps: { include: ["react/jsx-dev-runtime"] },
  plugins: [tailwindcss()],
  esbuild: { jsx: "automatic" },
  resolve: { alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) } },
};

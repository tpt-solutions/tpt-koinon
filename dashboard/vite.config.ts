import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 3000,
    proxy: {
      "/accounts": "http://localhost:8080",
      "/mandates": "http://localhost:8080",
      "/transfers": "http://localhost:8080",
      "/transactions": "http://localhost:8080",
      "/escrows": "http://localhost:8080",
      "/streams": "http://localhost:8080",
      "/rfps": "http://localhost:8080",
      "/proposals": "http://localhost:8080",
      "/negotiations": "http://localhost:8080",
      "/reputation": "http://localhost:8080",
      "/facts": "http://localhost:8080",
      "/stats": "http://localhost:8080",
      "/fiat": "http://localhost:8080",
    },
  },
});

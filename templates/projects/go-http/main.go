package main

import (
	"log"
	"net/http"
)

const address = "127.0.0.1:8080"

func routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /health", health)
	return mux
}

func health(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write([]byte(`{"status":"ok"}`))
}

func main() {
	log.Printf("http://%s/health", address)
	log.Fatal(http.ListenAndServe(address, routes()))
}

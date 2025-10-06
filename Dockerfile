# Use the official Rust image as the base image
FROM rust:1.90-slim AS builder

# Install system dependencies required for X11 development
RUN apt-get update && apt-get install -y \
    libx11-dev \
    libxinerama-dev \
    pkg-config \
    && rm -rf /var/lib/apt/lists/*

# Set the working directory
WORKDIR /app

# Copy the Cargo.toml and Cargo.lock files first for better Docker layer caching
COPY Cargo.toml Cargo.lock ./

# Create a dummy main.rs to build dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs

# Build dependencies (this layer will be cached if dependencies don't change)
RUN cargo build --release

# Remove the dummy main.rs and copy the actual source code
RUN rm src/main.rs
COPY src/ src/

# Build the actual application
RUN cargo build --release

# Create the output directory
RUN mkdir -p /app/out

# Copy the built binary to the output directory
RUN cp target/release/twmx /app/out/

# Create a minimal runtime image
FROM debian:bookworm-slim

# Install runtime dependencies for X11
RUN apt-get update && apt-get install -y \
    libx11-6 \
    libxinerama1 \
    && rm -rf /var/lib/apt/lists/*

# Create the output directory
RUN mkdir -p /app/out

# Copy the built binary from the builder stage
COPY --from=builder /app/out/twmx /app/out/

# Set the working directory
WORKDIR /app

# The binary is now available at /app/out/twmx
CMD ["ls", "-la", "/app/out/"]

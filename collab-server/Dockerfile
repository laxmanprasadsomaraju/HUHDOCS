FROM node:22-alpine
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --omit=dev && npm cache clean --force
COPY lib.mjs server.mjs ./
USER node
ENV COLLAB_PORT=1234
EXPOSE 1234
HEALTHCHECK --interval=15s --timeout=3s CMD node -e "fetch('http://127.0.0.1:1234').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"
CMD ["node", "server.mjs"]

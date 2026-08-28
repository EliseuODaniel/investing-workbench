interface ApiErrorLike {
  message?: unknown;
  response?: {
    status?: unknown;
    data?: {
      detail?: unknown;
    };
  };
}

function normalizeDetail(detail: unknown): string | null {
  if (typeof detail === 'string' && detail.trim()) {
    return detail.trim();
  }
  if (Array.isArray(detail)) {
    const messages = detail
      .map((item) =>
        typeof item === 'object' && item !== null && 'msg' in item
          ? String((item as { msg: unknown }).msg)
          : null
      )
      .filter((item): item is string => Boolean(item));
    return messages.length > 0 ? messages.join('; ') : null;
  }
  return null;
}

export function getApiErrorDetail(error: unknown): string | null {
  if (typeof error !== 'object' || error === null) {
    return null;
  }
  const candidate = error as ApiErrorLike;
  if (candidate.response?.status === 429) {
    return 'O computador está ocupado com outras análises. Aguarde alguns segundos e tente novamente.';
  }
  const responseDetail = normalizeDetail(candidate.response?.data?.detail);
  if (responseDetail) {
    return responseDetail;
  }
  return typeof candidate.message === 'string' && candidate.message.trim()
    ? candidate.message.trim()
    : null;
}

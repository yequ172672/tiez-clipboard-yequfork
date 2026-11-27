import { useEffect, useRef } from "react";

interface UseSearchFetchTriggerOptions {
  debouncedSearch: string;
  isComposing: boolean;
  typeFilter?: string | null;
  sortMode: string;
  fetchHistory: (reset?: boolean) => void;
}

export const useSearchFetchTrigger = ({
  debouncedSearch,
  isComposing,
  typeFilter,
  sortMode,
  fetchHistory
}: UseSearchFetchTriggerOptions) => {
  const fetchHistoryRef = useRef(fetchHistory);
  fetchHistoryRef.current = fetchHistory;

  useEffect(() => {
    // IMEs keep pinyin in the field before committing a character. Search
    // those Latin initials too so the user can find a tag without selecting
    // an IME candidate. Other composition stays deferred until it commits.
    const composingInitials = /^[a-z]{2,}$/i.test(debouncedSearch.trim());
    if (!isComposing || composingInitials) {
      fetchHistoryRef.current(true);
    }
  }, [debouncedSearch, typeFilter, sortMode, isComposing]);
};

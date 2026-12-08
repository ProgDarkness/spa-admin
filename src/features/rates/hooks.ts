import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { todayLocal } from '@/lib/datetime'
import type { ExchangeRate } from '@/lib/model'
import { QUERY_KEYS } from '@/lib/query-keys'
import { unwrap } from '@/lib/result'
import { getRate, listRates, listRatesByDate, upsertRate } from './api'

export function useRates() {
  return useQuery({
    queryKey: [QUERY_KEYS.rates],
    queryFn: async () => unwrap(await listRates()),
  })
}

export function useTodayRate() {
  const today = todayLocal()
  return useQuery({
    queryKey: [QUERY_KEYS.rates, 'day', today],
    queryFn: async () => unwrap(await getRate(today)),
  })
}

export function useTodayRates() {
  const today = todayLocal()
  return useQuery({
    queryKey: [QUERY_KEYS.rates, 'day', today, 'all'],
    queryFn: async () => unwrap(await listRatesByDate(today)),
  })
}

export function useUpsertRate() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async ({ date, name, rateBsPerUsdE4 }: Omit<ExchangeRate, 'id'>) =>
      unwrap(await upsertRate(date, rateBsPerUsdE4, name)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: [QUERY_KEYS.rates] }),
  })
}

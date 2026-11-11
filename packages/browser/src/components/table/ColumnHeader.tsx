import { cn, Text } from '@stump/components'
import type { ComponentProps } from 'react'

import { useTranslate } from '@/hooks/useTranslate'

type Props = {
	/** A full locale key, e.g. `shared.bookMetadata.publisher` */
	labelKey: string
	variant?: ComponentProps<typeof Text>['variant']
	className?: string
}

/**
 * NoirPanther: a translated column header. Column definitions live outside React components,
 * so a header renders this component instead of calling the translation hook itself.
 */
export function ColumnHeader({ labelKey, variant = 'secondary', className }: Props) {
	const { translate } = useTranslate()
	return (
		<Text size="sm" variant={variant} className={cn(className)}>
			{translate(labelKey)}
		</Text>
	)
}

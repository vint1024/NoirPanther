import { ComboBox as BaseComboBox, type ComboBoxProps } from '@stump/components'

import { useTranslate } from '@/hooks/useTranslate'

/**
 * NoirPanther: `@stump/components`' ComboBox falls back to English texts ("Select...",
 * "Filter...", "No results found") when a caller passes none. This one fills them in the UI's
 * language; a caller's own texts still win.
 */
export function ComboBox(props: ComboBoxProps) {
	const { t } = useTranslate()
	return (
		<BaseComboBox
			placeholder={t('components.comboBox.placeholder')}
			filterPlaceholder={t('components.comboBox.filterPlaceholder')}
			filterEmptyMessage={t('components.comboBox.filterEmptyMessage')}
			addOptionLabel={(filter) =>
				t('components.comboBox.addOption', { filter, interpolation: { escapeValue: false } })
			}
			{...props}
		/>
	)
}

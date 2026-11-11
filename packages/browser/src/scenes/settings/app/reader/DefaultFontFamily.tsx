import { Label } from '@stump/components'
import { isSupportedFont } from '@stump/sdk'
import { useCallback } from 'react'
import { useShallow } from 'zustand/react/shallow'

import { ComboBox } from '@/components/ComboBox'
import { useTranslate } from '@/hooks/useTranslate'
import { SUPPORTED_FONT_OPTIONS } from '@/scenes/settings/app/preferences/FontSelect'
import { useReaderStore } from '@/stores'

export default function DefaultFontFamily() {
	const { t, translate } = useTranslate()
	const {
		settings: { fontFamily },
		setSettings,
	} = useReaderStore(
		useShallow((state) => ({
			setSettings: state.setSettings,
			settings: state.settings,
		})),
	)

	const changeFont = useCallback(
		(font?: string) => {
			if (!font) {
				setSettings({ fontFamily: undefined })
			} else if (isSupportedFont(font) || isSupportedFont(font.toUpperCase())) {
				setSettings({ fontFamily: font.toUpperCase() })
			}
		},
		[setSettings],
	)

	return (
		<div className="py-1.5">
			<Label htmlFor="font-family">{translate('shared.epubSettings.typeface.label')}</Label>
			<ComboBox
				size="full"
				options={[
					{
						value: '',
						label: t('scenes.settings.app.reader.DefaultFontFamily.default'),
						fontClassName: '',
					},
				].concat(SUPPORTED_FONT_OPTIONS)}
				value={fontFamily ?? ''}
				onChange={changeFont}
			/>
		</div>
	)
}

import { cn, Heading, Text } from '@stump/components'

import { publicUrl } from '@/utils/publicUrl'

export type OwlType =
	// | 'search'
	| 'construction'
	// | 'developing'
	| 'shrug'
	// | 'empty'
	| 'error'
// | 'network-error'

// NoirPanther: the empty and error states show the app's own mascot — the panther cub — where
// Stump draws its owl. One drawing for both themes (it stands on a transparent ground), kept under
// the same three names so every call site of this component stays as upstream wrote it
const getOwl = (owl: OwlType): string | undefined => publicUrl(`/assets/mascots/${owl}.webp`)

type OwlProps = {
	owl: OwlType
} & Omit<React.ImgHTMLAttributes<HTMLImageElement>, 'src'>

export function Owl({ owl, className, ...props }: OwlProps) {
	const src = getOwl(owl)
	if (!src) return null
	// object-contain: the mascots are not square, and the box is
	return (
		<img
			src={src}
			alt=""
			className={cn('sm:size-98 size-72 object-contain', className)}
			{...props}
		/>
	)
}

type OwlEmptyStateProps = {
	owl?: OwlType
	title: string
	description?: string
	actions?: React.ReactNode
} & Omit<OwlProps, 'owl'>

export function OwlEmptyState({
	title,
	description,
	owl = 'shrug',
	actions,
	...owlProps
}: OwlEmptyStateProps) {
	return (
		<div className="gap-6 p-4 flex flex-1 flex-col items-center justify-center">
			<Owl owl={owl} {...owlProps} />

			<div className="gap-2 px-4 tablet:max-w-lg flex flex-col">
				<Heading size="lg" className="font-medium leading-6 text-center">
					{title}
				</Heading>
				{description && (
					<Text className="text-base text-center text-muted-foreground">{description}</Text>
				)}
			</div>

			{actions && <div className="gap-2 md:flex-row flex flex-col items-center">{actions}</div>}
		</div>
	)
}

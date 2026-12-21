import { Helmet } from 'react-helmet'

export function AppTitle(props: { title?: string }) {
	return (
		<Helmet titleTemplate="%s | NoirPanther" defaultTitle="NoirPanther">
			<title>{props.title}</title>
		</Helmet>
	)
}
